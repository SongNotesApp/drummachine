import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';

/// A file the user picked to open: its name and bytes.
typedef PickedFile = ({String name, Uint8List bytes});

/// The system file picker: where saves and exports go and what Open reads. Widget tests use a fake.
abstract class FilePort {
  /// Asks where to write [bytes], offering [name]. Returns false when the user cancels.
  Future<bool> save({
    required String name,
    required Uint8List bytes,
    required String mimeType,
  });

  /// Asks for a file to open. Null when the user cancels.
  Future<PickedFile?> open();
}

/// [FilePort] through the platform picker (Android's and iOS's document pickers, the portal on Linux).
class SystemFiles implements FilePort {
  const SystemFiles();

  @override
  Future<bool> save({
    required String name,
    required Uint8List bytes,
    required String mimeType,
  }) async =>
      await FilePicker.saveFile(
        fileName: name,
        bytes: bytes,
        mimeType: mimeType,
      ) !=
      null;

  /// Any file type: phones know no MIME type for `.songnotes`, so a filter would hide the files. The engine refuses anything else.
  @override
  Future<PickedFile?> open() async {
    final files = await FilePicker.pickFiles(dialogTitle: 'Open a project');
    if (files.isEmpty) return null;
    final file = files.first;
    return (name: file.name, bytes: await file.readAsBytes());
  }
}
