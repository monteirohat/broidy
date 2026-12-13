#!/usr/bin/env bash
# Puts the app, as it was built for release, into the file people
# download, on the system it's run on:
#
#   Mac      target/package/Broidy-<version>-macos.dmg           Broidy.app, for both kinds of Mac, in a
#                                                                disk image, to drag to Applications
#            target/package/Broidy-<version>-macos.zip           the same app, zipped
#   Windows  target/package/Broidy-<version>-windows-x64-setup.exe  the installer, which puts Broidy among
#                                                                the programs (desktop/windows/installer.iss,
#                                                                made by Inno Setup 6, which has to be there)
#            target/package/Broidy-<version>-windows-x64.zip     Broidy.exe, to run where it's unzipped
#            target/package/Broidy-<version>-windows-x64-store.msix  the Microsoft Store's package, to hand
#                                                                to the store, which signs it
#                                                                (desktop/windows/store, packed by the
#                                                                Windows SDK's makeappx, which has to be there)
#   Linux    target/package/broidy-<version>-linux-<arch>.tar.gz broidy, its icon, its desktop entry and
#                                                                the kinds of file it opens
#
# each with the licenses of what the app includes. Build first:
#
#   cargo build --release -p broidy-desktop
#   bash desktop/package.sh 0.2.0
#
# On a Mac, what was built for each kind of Mac is put together where both
# are there (--target aarch64-apple-darwin --target x86_64-apple-darwin);
# otherwise the app is for the Mac it was built on.
#
# The Mac's app is signed by no one unless it's said who signs it, and
# then it's sent to Apple to be checked (notarized) where it's said how:
#
#   BROIDY_SIGN_IDENTITY    the certificate, as the keychain names it:
#                           "Developer ID Application: A Name (TEAM123456)"
#   and one of
#   BROIDY_NOTARY_PROFILE   credentials kept with `xcrun notarytool store-credentials`
#   BROIDY_NOTARY_KEY       an App Store Connect API key's file (.p8), with
#                           BROIDY_NOTARY_KEY_ID and BROIDY_NOTARY_ISSUER
#   BROIDY_NOTARY_APPLE_ID  an Apple account, with BROIDY_NOTARY_TEAM and
#                           BROIDY_NOTARY_PASSWORD (an app-specific password)
#
# Signed and checked, a Mac opens it without asking; the disk image is
# signed and checked as the app is. The Release workflow runs this on the
# three systems.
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
    zip="$out/Broidy-$version-macos.zip"
    dmg="$out/Broidy-$version-macos.dmg"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    built=()
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        if [ -f "target/$target/release/Broidy" ]; then
            built+=("target/$target/release/Broidy")
        fi
    done
    if [ ${#built[@]} -eq 0 ]; then
        built=(target/release/Broidy)
    fi
    lipo -create "${built[@]}" -output "$app/Contents/MacOS/Broidy"
    cp desktop/macos/Broidy.icns "$app/Contents/Resources/Broidy.icns"
    cp desktop/macos/Bundle.plist "$app/Contents/Info.plist"
    plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
    plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"
    licenses "$app/Contents/Resources/licenses"

    identity="${BROIDY_SIGN_IDENTITY:-}"
    if [ -z "$identity" ]; then
        # Signed by no one: the Mac asks before it opens it the first time.
        codesign --force --sign - "$app"
        echo "Signed by no one."
    else
        # As Apple asks of what it checks: the hardened runtime, and the
        # time it was signed.
        codesign --force --options runtime --timestamp --sign "$identity" "$app"
        echo "Signed by $identity."
    fi
    codesign --verify --strict "$app"
    ditto -c -k --keepParent "$app" "$zip"

    how=()
    if [ -n "${BROIDY_NOTARY_PROFILE:-}" ]; then
        how=(--keychain-profile "$BROIDY_NOTARY_PROFILE")
    elif [ -n "${BROIDY_NOTARY_KEY:-}" ]; then
        how=(--key "$BROIDY_NOTARY_KEY" --key-id "$BROIDY_NOTARY_KEY_ID" --issuer "$BROIDY_NOTARY_ISSUER")
    elif [ -n "${BROIDY_NOTARY_APPLE_ID:-}" ]; then
        how=(--apple-id "$BROIDY_NOTARY_APPLE_ID" --team-id "$BROIDY_NOTARY_TEAM" --password "$BROIDY_NOTARY_PASSWORD")
    fi
    if [ ${#how[@]} -gt 0 ]; then
        if [ -z "$identity" ]; then
            echo "Apple checks only what's signed: say who signs it, in BROIDY_SIGN_IDENTITY." >&2
            exit 1
        fi
        # Apple checks it, and what it says is fastened to the app, for a
        # Mac that isn't connected to read; then the file is made again.
        xcrun notarytool submit "$zip" "${how[@]}" --wait
        xcrun stapler staple "$app"
        rm "$zip"
        ditto -c -k --keepParent "$app" "$zip"
        echo "Checked by Apple."
    else
        echo "Not sent to Apple to be checked."
    fi

    # The disk image: the app, as it is by now, beside a way to
    # Applications, to drag it there.
    room="$out/image"
    mkdir -p "$room"
    ditto "$app" "$room/Broidy.app"
    ln -s /Applications "$room/Applications"
    # The system says now and then that the disk is busy, where something
    # else of its own is looking at it: again, then.
    tries=0
    until hdiutil create -quiet -volname Broidy -srcfolder "$room" -fs HFS+ -format UDZO -ov "$dmg"; do
        tries=$((tries + 1))
        if [ "$tries" -ge 5 ]; then
            echo "The disk image couldn't be made." >&2
            exit 1
        fi
        sleep 5
    done
    rm -rf "$room"
    if [ -n "$identity" ]; then
        codesign --force --timestamp --sign "$identity" "$dmg"
    fi
    if [ ${#how[@]} -gt 0 ]; then
        # The image is checked as the app was, and holds what Apple says
        # of it too.
        xcrun notarytool submit "$dmg" "${how[@]}" --wait
        xcrun stapler staple "$dmg"
        echo "The disk image checked by Apple."
    fi
    ;;
Linux)
    name="broidy-$version-linux-$(uname -m)"
    mkdir -p "$out/$name"
    cp target/release/Broidy "$out/$name/broidy"
    cp desktop/linux/broidy.desktop desktop/linux/broidy-mime.xml "$out/$name/"
    cp desktop/linux/README.txt "$out/$name/README.txt"
    cp desktop/assets/icon.png "$out/$name/broidy.png"
    licenses "$out/$name/licenses"
    tar -C "$out" -czf "$out/$name.tar.gz" "$name"
    ;;
MINGW* | MSYS* | CYGWIN*)
    name="Broidy-$version-windows-x64"
    mkdir -p "$out/$name"
    cp target/release/Broidy.exe "$out/$name/Broidy.exe"
    licenses "$out/$name/licenses"
    (cd "$out" && 7z a -tzip "$name.zip" "$name" > /dev/null)

    # The installer, of the same folder.
    maker="$(command -v ISCC || command -v iscc || true)"
    if [ -z "$maker" ] && [ -f "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" ]; then
        maker="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
    fi
    if [ -z "$maker" ]; then
        echo "The installer is made by Inno Setup 6, which isn't here: https://jrsoftware.org/isdl.php" >&2
        exit 1
    fi
    BROIDY_VERSION="$version" "$maker" desktop/windows/installer.iss > "$out/installer.log" || {
        cat "$out/installer.log" >&2
        exit 1
    }
    rm "$out/installer.log"

    # The Microsoft Store's package. The store takes no version that
    # starts with 0 and keeps the fourth number for itself: the first
    # number is one more than the app's there, so 0.2.0 is 1.2.0.0 and
    # 1.0.0 will be 2.0.0.0, each after the one before it.
    kit="$(ls -d "/c/Program Files (x86)/Windows Kits/10/bin/10."*/x64 2> /dev/null | sort -V | tail -1)"
    if [ -z "$kit" ] || [ ! -f "$kit/makeappx.exe" ]; then
        echo "The store's package is packed by the Windows SDK's makeappx, which isn't here." >&2
        exit 1
    fi
    theirs="$((${version%%.*} + 1)).${version#*.}.0"
    room="$out/store"
    mkdir -p "$room/Assets"
    cp "$out/$name/Broidy.exe" "$room/Broidy.exe"
    cp -R "$out/$name/licenses" "$room/licenses"
    cp desktop/windows/store/*.png "$room/Assets/"
    sed "s/Version=\"VERSION\"/Version=\"$theirs\"/" desktop/windows/store/AppxManifest.xml > "$room/AppxManifest.xml"
    MSYS_NO_PATHCONV=1 "$kit/makeappx.exe" pack /o /d "$room" /p "$out/$name-store.msix" > "$out/store.log" || {
        cat "$out/store.log" >&2
        exit 1
    }
    rm -r "$room" "$out/store.log"
    ;;
*)
    echo "desktop/package.sh doesn't know this system: $(uname -s)" >&2
    exit 1
    ;;
esac

ls -l "$out"
