# The Rust side (drummachine-bridge) for iOS: cargokit builds it as a static library before the plugin compiles, and the app links all
# of it (-force_load) so the Dart FFI calls find their symbols in the process.
Pod::Spec.new do |s|
  s.name             = 'rust_lib_drummachine'
  s.version          = '0.0.1'
  s.summary          = 'The SongNotes drummachine Rust library for iOS.'
  s.homepage         = 'https://songnotes.weirdbrains.com'
  s.license          = { :file => '../cargokit/LICENSE' }
  s.author           = { 'Weird Brains' => 'michael@weirdbrains.com' }
  s.source           = { :path => '.' }
  s.source_files     = 'Classes/**/*'
  s.dependency 'Flutter'
  s.platform         = :ios, '13.0'
  s.swift_version    = '5.0'
  # What the Rust code links against: cpal's audio units and session, the C++ runtime (signalsmith-stretch), networking.
  s.frameworks       = 'AudioToolbox', 'AVFoundation', 'CoreAudio', 'CoreFoundation', 'Security', 'SystemConfiguration'
  s.libraries        = 'c++'
  s.script_phase = {
    :name => 'Build Rust library',
    # bindgen (signalsmith-stretch's build script) gives clang the Rust triple `arm64-apple-ios-sim`, which clang rejects ("version 'sim' in
    # target triple is invalid"); the Simulator build needs `arm64-apple-ios-simulator`. The variable only exists for that one target.
    :script => 'export BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_ios_sim="--target=arm64-apple-ios-simulator"; sh "$PODS_TARGET_SRCROOT/../cargokit/build_pod.sh" ../../../crates/drummachine-bridge drummachine_bridge',
    :execution_position => :before_compile,
    :input_files => ['${BUILT_PRODUCTS_DIR}/cargokit_phony'],
    :output_files => ["${BUILT_PRODUCTS_DIR}/libdrummachine_bridge.a"],
  }
  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    'EXCLUDED_ARCHS[sdk=iphonesimulator*]' => 'i386',
    'OTHER_LDFLAGS' => '-force_load ${BUILT_PRODUCTS_DIR}/libdrummachine_bridge.a',
  }
end
