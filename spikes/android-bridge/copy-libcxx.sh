#!/bin/sh
# signalsmith-stretch is C++, so librust_lib_bridge_app.so needs libc++_shared.so next to it in the APK.
# Copies it from the NDK into the app's jniLibs (git-ignored). Usage: ./copy-libcxx.sh [NDK_DIR]
set -eu
ndk=${1:-$HOME/Android/Sdk/ndk/28.2.13676358}
sys=$ndk/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib
dst=$(dirname "$0")/bridge_app/android/app/src/main/jniLibs
for p in "x86_64:x86_64-linux-android" "arm64-v8a:aarch64-linux-android" "x86:i686-linux-android" "armeabi-v7a:arm-linux-androideabi"; do
  abi=${p%%:*}; tri=${p#*:}
  mkdir -p "$dst/$abi"; cp "$sys/$tri/libc++_shared.so" "$dst/$abi/"
done
