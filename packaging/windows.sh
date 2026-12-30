#!/usr/bin/env bash
# Builds OpenAVA for Windows, on Windows with Git Bash, and tries both files out:
#
#   dist/openava-<version>-windows-x64.msi            the installer
#   dist/openava-<version>-windows-x64-portable.zip   to unpack and start, where installing is not allowed
#
# The check installs and removes OpenAVA for real, so only for runners: leave it out with --no-check.
# Needs the .NET SDK for the WiX Toolset, jq, and Windows' own tools.
. "$(dirname "$0")/env.sh"

target=x86_64-pc-windows-msvc
wix=5.0.2
name=openava-$VERSION-windows-x64
bin=target/$target/release

# With the C runtime built in, no Visual C++ package has to be installed.
CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static" \
    cargo build --release --locked --target "$target" -p openava-gui
if grep -qai vcruntime140 "$bin/openava.exe"; then
    echo "openava.exe needs the Visual C++ runtime" >&2
    exit 1
fi
draw_icons

folder=$WORK/$name-portable
copy_licences "$folder"
cp "$bin/openava.exe" "$folder/"
powershell -NoProfile -Command "Compress-Archive -Force -Path '$(cygpath -w "$folder")' -DestinationPath '$(cygpath -w "$DIST/$name-portable.zip")'"

# The UpgradeCode is how Windows recognises OpenAVA in every version: never change it.
cat > "$WORK/openava.wxs" <<END
<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs" xmlns:ui="http://wixtoolset.org/schemas/v4/wxs/ui">
  <Package Name="OpenAVA" Manufacturer="Pagahondra" Version="${VERSION%%-*}" Language="1031"
           UpgradeCode="E759CD17-2611-4A70-942C-481E4D286824" Scope="perMachine">
    <SummaryInformation Description="OpenAVA $VERSION" />
    <MajorUpgrade AllowSameVersionUpgrades="yes" DowngradeErrorMessage="Eine neuere Version von OpenAVA ist schon installiert." />
    <MediaTemplate EmbedCab="yes" CompressionLevel="high" />

    <Icon Id="openava.ico" SourceFile="icons/openava.ico" />
    <Property Id="ARPPRODUCTICON" Value="openava.ico" />
    <Property Id="ARPURLINFOABOUT" Value="$HOMEPAGE" />
    <Property Id="ARPHELPLINK" Value="$HOMEPAGE/issues" />
    <Property Id="ARPNOMODIFY" Value="1" />

    <!-- A new version goes where the one before was put. -->
    <Property Id="INSTALLFOLDER" Secure="yes">
      <RegistrySearch Id="LastFolder" Root="HKLM" Key="Software\\OpenAVA" Name="InstallFolder" Type="directory" />
    </Property>
    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="OpenAVA" />
    </StandardDirectory>
    <Feature Id="Main" Title="OpenAVA">
      <Component Directory="INSTALLFOLDER">
        <File Id="Program" Source="$name-portable/openava.exe" KeyPath="yes">
          <Shortcut Id="StartMenu" Directory="ProgramMenuFolder" Name="OpenAVA" WorkingDirectory="INSTALLFOLDER"
                    Description="Ausschreibung und Angebot" Icon="openava.ico" Advertise="yes" />
        </File>
        <RegistryValue Root="HKLM" Key="Software\\OpenAVA" Name="InstallFolder" Value="[INSTALLFOLDER]" />
      </Component>
      <Component Directory="INSTALLFOLDER"><File Source="$name-portable/LICENSE-MIT" /></Component>
      <Component Directory="INSTALLFOLDER"><File Source="$name-portable/LICENSE-APACHE" /></Component>
      <Component Directory="INSTALLFOLDER"><File Source="$name-portable/THIRD-PARTY.txt" /></Component>
    </Feature>

    <!-- Welcome, folder, ready: the page with a licence to accept is left out, nothing has to be accepted. -->
    <ui:WixUI Id="WixUI_InstallDir" InstallDirectory="INSTALLFOLDER" />
    <UI>
      <Publish Dialog="WelcomeDlg" Control="Next" Event="NewDialog" Value="InstallDirDlg" Order="9" Condition="NOT Installed" />
      <Publish Dialog="InstallDirDlg" Control="Back" Event="NewDialog" Value="WelcomeDlg" Order="9" />
    </UI>
  </Package>
</Wix>
END
dotnet tool install --tool-path "$WORK/wix" wix --version "$wix"
build_msi() { # file
    (cd "$WORK" && wix/wix.exe build openava.wxs -arch x64 -culture de-DE -pdbtype none \
        -ext WixToolset.UI.wixext -o "$(cygpath -w "$1")")
}
(cd "$WORK" && wix/wix.exe extension add "WixToolset.UI.wixext/$wix")
build_msi "$DIST/$name.msi"

[ "${1:-}" != --no-check ] || exit 0

# ---- Installs, updates and removes it, and opens the window, as a person would -------------------
msi() { # /i or /x, package, more
    local status=0
    MSYS2_ARG_CONV_EXCL='*' msiexec "$1" "$(cygpath -w "$2")" /qn /norestart /l "$(cygpath -w "$WORK/msi.log")" "${@:3}" || status=$?
    # 194 is what a byte leaves of 3010: done, Windows wants to be restarted.
    if [ "$status" -ne 0 ] && [ "$status" -ne 194 ]; then
        iconv -f UTF-16LE -t UTF-8 "$WORK/msi.log" | tail -n 40
        echo "msiexec $1 ended with $status" >&2
        exit 1
    fi
}
opens() { # program
    "$1" --version
    OPENAVA_DB="$(cygpath -w "$WORK/check.db")" "$1" &
    local title=
    for _ in $(seq 40); do
        sleep 1
        title=$(powershell -NoProfile -Command '(Get-Process openava -ErrorAction SilentlyContinue).MainWindowTitle' | tr -d '\r')
        [ "$title" != OpenAVA ] || break
    done
    [ "$title" = OpenAVA ] || { echo "$1 opened no window: '$title'" >&2; exit 1; }
    [ -s "$WORK/check.db" ]
    powershell -NoProfile -Command 'Stop-Process -Name openava'
    sleep 1
}

mkdir "$WORK/unpacked"
powershell -NoProfile -Command "Expand-Archive '$(cygpath -w "$DIST/$name-portable.zip")' '$(cygpath -w "$WORK/unpacked")'"
opens "$WORK/unpacked/$name-portable/openava.exe"

elsewhere=$WORK/elsewhere
msi /i "$DIST/$name.msi" "INSTALLFOLDER=$(cygpath -w "$elsewhere")"
opens "$elsewhere/openava.exe"
# Built again it counts as another version. It has to find the folder by itself.
build_msi "$WORK/again.msi"
msi /i "$WORK/again.msi"
[ -f "$elsewhere/openava.exe" ] || { echo "the update did not stay in its folder" >&2; exit 1; }
msi /x "$WORK/again.msi"
[ ! -e "$elsewhere/openava.exe" ] || { echo "openava.exe is still there after removing it" >&2; exit 1; }
echo "ok: the zip runs, the installer installs, updates in place and removes"
