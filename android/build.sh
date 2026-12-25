#!/usr/bin/env bash
# Builds the Android app on Linux and without Gradle: Rust, resources, Java, APK and signature.
#
#   android/build.sh                      -> target/android/cenzontle-live.apk
#   ABIS=x86_64 TEST=1 android/build.sh      to try it on an emulator
#
# It needs Rust, a JDK (17 or later), zip and, in ANDROID_HOME, a platform, the build-tools and the NDK.
#   ABIS                  arm64-v8a and armeabi-v7a unless told otherwise; also x86_64 and x86
#   TEST=1                accepts debugging and the options of android/test.py. Not for publishing.
#   ANDROID_KEY_BASE64    keystore in base64, and ANDROID_KEY_PASSWORD its password.
#                         Without them it is signed with a throwaway key.
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "build.sh: $*" >&2; exit 1; }
# The highest numeric version in a folder, not counting betas or extensions.
newest() { find "$1" -mindepth 1 -maxdepth 1 -printf '%f\n' 2>/dev/null | grep -E "^$2[0-9]+(\.[0-9]+)*$" | sort -V | tail -1; }

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
[ -d "$sdk" ] || fail "ANDROID_HOME must point to the Android SDK."
tools=$sdk/build-tools/$(newest "$sdk/build-tools" "")
platform=$(newest "$sdk/platforms" android-)
ndk=${ANDROID_NDK_HOME:-$sdk/ndk/$(newest "$sdk/ndk" "")}
[ -x "$tools/aapt2" ] || fail "the build-tools are missing."
[ -n "$platform" ] || fail "a platform is missing, e.g. “platforms;android-36”."
compilers=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
[ -d "$compilers" ] || fail "the NDK is missing."
android_jar=$sdk/platforms/$platform/android.jar

min_sdk=23
# Every Android version changes the rules for services and audio: raise it only after reading them.
# With 37, also, webhooks to another computer on the network would stop arriving without one more permission.
target_sdk=$(printf '%s\n' 36 "${platform#android-}" | cut -d. -f1 | sort -n | head -1)
[ "$target_sdk" -ge 35 ] || fail "the platform $platform is too old: 35 or later is needed."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r major minor patch <<<"${version%%-*}"
code=$((major * 10000 + minor * 100 + patch))
echo "Version $version ($code), $platform, build-tools ${tools##*/}, NDK ${ndk##*/}"

out=${CARGO_TARGET_DIR:-target}/android
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$out/work
rm -rf "$work"
mkdir -p "$work/lib" "$work/java" "$work/classes" "$work/dex"

for abi in ${ABIS:-arm64-v8a armeabi-v7a}; do
  options=()
  case $abi in
    arm64-v8a) rust=aarch64-linux-android clang=aarch64-linux-android ;;
    armeabi-v7a) rust=armv7-linux-androideabi clang=armv7a-linux-androideabi ;;
    x86_64) rust=x86_64-linux-android clang=x86_64-linux-android ;;
    x86) rust=i686-linux-android clang=i686-linux-android ;;
    *) fail "I don't know the ABI “$abi”." ;;
  esac
  # Some 64-bit phones have 16 KB memory pages.
  case $abi in arm64-v8a | x86_64) options=(-C "link-arg=-Wl,-z,max-page-size=16384") ;; esac
  rustup target add "$rust"
  clang=$compilers/$clang$min_sdk-clang
  variable=${rust//-/_}
  # Used by Rust's linker and by the OpenSSL that goes inside.
  env "CARGO_TARGET_${variable^^}_LINKER=$clang" "CC_$variable=$clang" \
    "AR_$variable=$compilers/llvm-ar" "RANLIB_$variable=$compilers/llvm-ranlib" \
    cargo rustc --release --locked --lib --crate-type cdylib --target "$rust" -- "${options[@]}"
  mkdir -p "$work/lib/$abi"
  cp "${CARGO_TARGET_DIR:-target}/$rust/release/libcenzontle_live.so" "$work/lib/$abi/"
done

debug=()
if [ "${TEST:-}" = 1 ]; then debug=(--debug-mode); fi
"$tools/aapt2" compile --dir android/res -o "$work/res.zip"
"$tools/aapt2" link -I "$android_jar" --manifest android/AndroidManifest.xml --java "$work/java" -o "$work/app.apk" \
  --min-sdk-version $min_sdk --target-sdk-version "$target_sdk" --version-code "$code" --version-name "$version" "${debug[@]}" "$work/res.zip"

# Against android.jar and not the JDK: using something Android lacks is an error here and not on the phone.
find android/java "$work/java" -name '*.java' -print0 |
  xargs -0 javac -source 8 -target 8 -bootclasspath "$android_jar:$tools/core-lambda-stubs.jar" -encoding UTF-8 -Xlint:all,-options,-serial,-deprecation -d "$work/classes"
find "$work/classes" -name '*.class' -print0 |
  xargs -0 "$tools/d8" --release --min-api $min_sdk --lib "$android_jar" --output "$work/dex"

# The libraries go uncompressed: Android uses them straight from the APK, without copying them.
(cd "$work" && zip -q -0 -r app.apk lib && zip -q -j app.apk dex/classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/app.apk" "$work/aligned.apk"

apk=$out/cenzontle-live.apk
if [ -n "${ANDROID_KEY_BASE64:-}" ] && [ -n "${ANDROID_KEY_PASSWORD:-}" ]; then
  key=$(mktemp)
  trap 'rm -f "$key"' EXIT
  base64 -d <<<"$ANDROID_KEY_BASE64" >"$key"
else
  key=$out/test-key.p12
  export ANDROID_KEY_PASSWORD=throwaway
  if [ ! -f "$key" ]; then
    keytool -genkeypair -keystore "$key" -storetype PKCS12 -storepass "$ANDROID_KEY_PASSWORD" -alias test -keyalg RSA -keysize 3072 -validity 10000 -dname CN=test
  fi
  echo "WARNING: signed with a throwaway key. A phone that already has the app will not accept it as an" >&2
  echo "update. To publish, set ANDROID_KEY_BASE64 and ANDROID_KEY_PASSWORD." >&2
fi
"$tools/apksigner" sign --ks "$key" --ks-pass env:ANDROID_KEY_PASSWORD --out "$apk" "$work/aligned.apk"
rm -f "$apk.idsig"
echo "Ready: $apk ($(($(stat -c %s "$apk") / 1024)) KB)"
