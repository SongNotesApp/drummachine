//! A content store: audio is kept by the BLAKE3 hash of its bytes, so a project is the same on every device and an instrument is
//! imported once however many keys use it.

use crate::error::CoreError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// The BLAKE3 hash of some stored bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentRef(pub [u8; 32]);

impl ContentRef {
    /// The reference of `bytes`.
    pub fn of(bytes: &[u8]) -> ContentRef {
        ContentRef(*blake3::hash(bytes).as_bytes())
    }

    /// Lower-case hex, 64 characters.
    pub fn to_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn from_hex(text: &str) -> Option<ContentRef> {
        if text.len() != 64 || !text.is_ascii() {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(ContentRef(out))
    }
}

impl fmt::Debug for ContentRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentRef({})", &self.to_hex()[..12])
    }
}

impl fmt::Display for ContentRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

impl Serialize for ContentRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        ContentRef::from_hex(&text).ok_or_else(|| serde::de::Error::custom("a content reference is 64 hex digits"))
    }
}

/// Where audio bytes live.
pub trait ContentStore {
    /// Stores `bytes` and returns their reference. Storing the same bytes again is a no-op.
    fn put(&mut self, bytes: &[u8]) -> Result<ContentRef, CoreError>;

    /// The bytes behind a reference, checked against their hash.
    fn get(&self, reference: &ContentRef) -> Result<Vec<u8>, CoreError>;

    fn contains(&self, reference: &ContentRef) -> bool;
}

/// A store in memory, for tests and for projects not yet saved.
#[derive(Debug, Clone, Default)]
pub struct MemoryStore {
    items: HashMap<ContentRef, Vec<u8>>,
}

impl MemoryStore {
    pub fn new() -> MemoryStore {
        MemoryStore::default()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Every reference held, in no particular order.
    pub fn references(&self) -> impl Iterator<Item = &ContentRef> {
        self.items.keys()
    }
}

impl ContentStore for MemoryStore {
    fn put(&mut self, bytes: &[u8]) -> Result<ContentRef, CoreError> {
        let r = ContentRef::of(bytes);
        self.items.entry(r).or_insert_with(|| bytes.to_vec());
        Ok(r)
    }

    fn get(&self, reference: &ContentRef) -> Result<Vec<u8>, CoreError> {
        let bytes = self.items.get(reference).ok_or_else(|| CoreError::MissingContent(reference.to_hex()))?;
        if ContentRef::of(bytes) != *reference {
            return Err(CoreError::CorruptContent(reference.to_hex()));
        }
        Ok(bytes.clone())
    }

    fn contains(&self, reference: &ContentRef) -> bool {
        self.items.contains_key(reference)
    }
}

/// A store in a directory: one file per item, named by its hash.
#[derive(Debug, Clone)]
pub struct DirStore {
    root: PathBuf,
}

impl DirStore {
    /// A store in `root`, which is created when the first item is stored.
    pub fn new(root: impl Into<PathBuf>) -> DirStore {
        DirStore { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, r: &ContentRef) -> PathBuf {
        self.root.join(format!("{}.wav", r.to_hex()))
    }
}

impl ContentStore for DirStore {
    fn put(&mut self, bytes: &[u8]) -> Result<ContentRef, CoreError> {
        let r = ContentRef::of(bytes);
        let path = self.path(&r);
        if !path.exists() {
            std::fs::create_dir_all(&self.root)?;
            let tmp = self.root.join(format!("{}.tmp", r.to_hex()));
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &path)?;
        }
        Ok(r)
    }

    fn get(&self, reference: &ContentRef) -> Result<Vec<u8>, CoreError> {
        let bytes = match std::fs::read(self.path(reference)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(CoreError::MissingContent(reference.to_hex())),
            Err(e) => return Err(e.into()),
        };
        if ContentRef::of(&bytes) != *reference {
            return Err(CoreError::CorruptContent(reference.to_hex()));
        }
        Ok(bytes)
    }

    fn contains(&self, reference: &ContentRef) -> bool {
        self.path(reference).is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_then_get_returns_the_bytes_and_the_same_bytes_share_a_reference() {
        let mut s = MemoryStore::new();
        let a = s.put(b"kick").unwrap();
        let b = s.put(b"kick").unwrap();
        assert_eq!(a, b);
        assert_eq!(s.len(), 1);
        assert_eq!(s.get(&a).unwrap(), b"kick");
        assert_ne!(a, s.put(b"snare").unwrap());
    }

    #[test]
    fn a_reference_is_the_blake3_hash_in_hex() {
        let r = ContentRef::of(b"");
        assert_eq!(r.to_hex(), "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
        assert_eq!(ContentRef::from_hex(&r.to_hex()), Some(r));
        assert_eq!(ContentRef::from_hex("zz"), None);
        assert_eq!(ContentRef::from_hex(&"g".repeat(64)), None);
    }

    #[test]
    fn missing_and_corrupt_content_are_errors() {
        let mut s = MemoryStore::new();
        assert!(matches!(s.get(&ContentRef::of(b"x")), Err(CoreError::MissingContent(_))));
        let r = s.put(b"abc").unwrap();
        s.items.get_mut(&r).unwrap()[0] ^= 1;
        assert!(matches!(s.get(&r), Err(CoreError::CorruptContent(_))));
    }

    #[test]
    fn a_directory_store_round_trips_and_detects_tampering() {
        let dir = std::env::temp_dir().join(format!("dm-content-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = DirStore::new(dir.join("audio"));
        let r = s.put(b"hello").unwrap();
        assert!(s.contains(&r));
        assert_eq!(s.get(&r).unwrap(), b"hello");
        assert_eq!(s.put(b"hello").unwrap(), r);
        std::fs::write(s.path(&r), b"hellp").unwrap();
        assert!(matches!(s.get(&r), Err(CoreError::CorruptContent(_))));
        std::fs::remove_file(s.path(&r)).unwrap();
        assert!(matches!(s.get(&r), Err(CoreError::MissingContent(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reference_serializes_as_a_hex_string() {
        let r = ContentRef::of(b"abc");
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(json, format!("\"{}\"", r.to_hex()));
        assert_eq!(serde_json::from_str::<ContentRef>(&json).unwrap(), r);
        assert!(serde_json::from_str::<ContentRef>("\"abc\"").is_err());
    }
}
