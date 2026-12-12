#!/usr/bin/env bash
# Puts the app, as it was built for release, into the file people
# download, on the system it's run on:
#
#   Mac      target/package/Broidy-<version>-macos.zip           Broidy.app, for both kinds of Mac
#   Windows  target/package/Broidy-<version>-windows-x64.zip     Broidy.exe
#   Linux    target/package/broidy-<version>-linux-<arch>.tar.gz broidy, its icon and its desktop entry
#
# each with the licenses of what the app includes. Build first:
#
#   cargo build --release -p broidy-desktop
#   bash desktop/package.sh 0.2.0
#
# On a Mac, what was built for each kind of Mac is put together where both
# are there (--target aarch64-apple-darwin --target x86_64-apple-darwin);
# otherwise the app is for the Mac it was built on. The Release workflow
# runs this on the three systems.
set -euo pipefail
cd "$(dirname "$0")/.."

version="${1:?the version, as in: bash desktop/package.sh 0.2.0}"
out=target/package
rm -rf "$out"
mkdir -p "$out"

# The licenses of Broidy and of what it includes, into a folder.
licenses() {
    mkdir -p "$1/fonts" "$1/vendor"
    cp LICENSE CREDITS.md "$1/"
    cp fonts/licenses/* desktop/assets/fonts/licenses/* "$1/fonts/"
    cp engine/src/machines/LICENSE-APACHE.txt "$1/machines-LICENSE-APACHE.txt"
    cp desktop/assets/icons/LICENSE-lucide.txt "$1/icons-LICENSE-lucide.txt"
    for theirs in vendor/*/LICENSE-*; do
        cp "$theirs" "$1/vendor/$(basename "$(dirname "$theirs")")-$(basename "$theirs")"
    done
}

case "$(uname -s)" in
Darwin)
    app="$out/Broidy.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    built=()
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        if [ -f "target/$target/release/broidy" ]; then
            built+=("target/$target/release/broidy")
        fi
    done
    if [ ${#built[@]} -eq 0 ]; then
        built=(target/release/broidy)
    fi
    lipo -create "${built[@]}" -output "$app/Contents/MacOS/broidy"
    cp desktop/macos/Broidy.icns "$app/Contents/Resources/Broidy.icns"
    cp desktop/macos/Bundle.plist "$app/Contents/Info.plist"
    plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
    plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"
    licenses "$app/Contents/Resources/licenses"
    # Signed by no one: the Mac asks before it opens it the first time.
    codesign --force --sign - "$app"
    ditto -c -k --keepParent "$app" "$out/Broidy-$version-macos.zip"
    ;;
Linux)
    name="broidy-$version-linux-$(uname -m)"
    mkdir -p "$out/$name"
    cp target/release/broidy desktop/linux/broidy.desktop "$out/$name/"
    cp desktop/linux/README.txt "$out/$name/README.txt"
    cp desktop/assets/icon.png "$out/$name/broidy.png"
    licenses "$out/$name/licenses"
    tar -C "$out" -czf "$out/$name.tar.gz" "$name"
    ;;
MINGW* | MSYS* | CYGWIN*)
    name="Broidy-$version-windows-x64"
    mkdir -p "$out/$name"
    cp target/release/broidy.exe "$out/$name/Broidy.exe"
    licenses "$out/$name/licenses"
    (cd "$out" && 7z a -tzip "$name.zip" "$name" > /dev/null)
    ;;
*)
    echo "desktop/package.sh doesn't know this system: $(uname -s)" >&2
    exit 1
    ;;
esac

ls -l "$out"
