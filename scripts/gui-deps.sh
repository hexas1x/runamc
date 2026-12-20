#!/usr/bin/env bash
# Runa — runtime dependency check for the Qt/QML GUI (runa-gui).
#
# Usage:
#   scripts/gui-deps.sh [--quiet] <path-to-runa-gui>
#
# Reports what runa-gui needs at runtime and what is missing on this system:
#   * shared libraries that the dynamic loader cannot find (ldd);
#   * the Qt version the binary was built against (symbol version tags, e.g.
#     Qt_6.12) and the Qt version installed here;
#   * the QML modules imported by the GUI (QtQuick.Controls, Layouts, ...).
#
# Exits 0 when the GUI should start, 1 when something is missing, 2 on usage
# errors. Messages are English on purpose: this script runs in the public
# installer and in CI.
#
# The GUI is dynamically linked against the system Qt 6, so a release binary
# only runs where the installed Qt is at least as new as the build machine's.

set -uo pipefail

usage() {
    sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'
}

quiet=0
bin=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --quiet)
            quiet=1
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        -*)
            echo "error: unknown argument '$1'" >&2
            usage >&2
            exit 2
            ;;
        *)
            if [[ -n "$bin" ]]; then
                echo "error: expected a single binary path" >&2
                exit 2
            fi
            bin="$1"
            shift
            ;;
    esac
done

if [[ -z "$bin" ]]; then
    usage >&2
    exit 2
fi
if [[ ! -f "$bin" ]]; then
    echo "error: no such file: $bin" >&2
    exit 2
fi

say() {
    [[ "$quiet" -eq 1 ]] || printf '%s\n' "$*"
}

warn() {
    printf 'warning: %s\n' "$*" >&2
}

# QML modules imported by gui/qml/*.qml, including the ones QtQuick.Controls
# pulls in transitively.
QML_MODULES=(
    QtQuick
    QtQuick/Controls
    QtQuick/Dialogs
    QtQuick/Templates
    QtQuick/Layouts
    QtQuick/Shapes
    QtQuick/Window
    QtQml
    QtQml/WorkerScript
)

# ---------------------------------------------------------------- libraries

missing_libs=()
loader_ok=1
if command -v ldd >/dev/null 2>&1; then
    ldd_out="$(LC_ALL=C ldd "$bin" 2>/dev/null || true)"
    if [[ -z "$ldd_out" ]] || grep -q "not a dynamic executable" <<<"$ldd_out"; then
        loader_ok=0
    else
        while IFS= read -r lib; do
            [[ -n "$lib" ]] && missing_libs+=("$lib")
        done < <(awk '/not found/ { print $1 }' <<<"$ldd_out" | sort -u)
    fi
else
    loader_ok=0
fi

# ------------------------------------------------------------- Qt versions

# Prints the Qt symbol version tags a file references or defines, highest last.
qt_tags() {
    local file="$1"
    if command -v readelf >/dev/null 2>&1; then
        readelf -V "$file" 2>/dev/null | grep -oE 'Qt_6(\.[0-9]+)*' || true
    elif command -v strings >/dev/null 2>&1; then
        strings "$file" 2>/dev/null | grep -oE 'Qt_6(\.[0-9]+)*' || true
    fi | sort -uV
}

required_tag=""
if command -v readelf >/dev/null 2>&1 || command -v strings >/dev/null 2>&1; then
    required_tag="$(qt_tags "$bin" | tail -1)"
fi
required_ver="${required_tag#Qt_}"

qt_core=""
if [[ "$loader_ok" -eq 1 ]]; then
    qt_core="$(awk '/libQt6Core\.so\.6/ { print $3; exit }' <<<"$ldd_out")"
fi
if [[ -z "$qt_core" || ! -e "$qt_core" ]] && command -v ldconfig >/dev/null 2>&1; then
    qt_core="$(ldconfig -p 2>/dev/null | awk '$1 == "libQt6Core.so.6" { print $NF; exit }')"
fi

installed_ver=""
if command -v qmake6 >/dev/null 2>&1; then
    installed_ver="$(qmake6 -query QT_VERSION 2>/dev/null || true)"
fi
if [[ -z "$installed_ver" && -n "$qt_core" ]]; then
    installed_ver="$(qt_tags "$qt_core" | tail -1)"
    installed_ver="${installed_ver#Qt_}"
fi

qt_mismatch=0
if [[ -n "$required_ver" ]]; then
    if [[ -z "$qt_core" ]]; then
        qt_mismatch=1
    elif command -v readelf >/dev/null 2>&1; then
        # Authoritative check: does the installed Qt define the version tags
        # that the binary was linked against?
        # (capture first: `readelf | grep -q` trips pipefail via SIGPIPE)
        qt_lib_versions="$(readelf -V "$qt_core" 2>/dev/null || true)"
        if ! grep -qF "$required_tag" <<<"$qt_lib_versions"; then
            qt_mismatch=1
        fi
    elif [[ -n "$installed_ver" ]]; then
        newest="$(printf '%s\n%s\n' "$installed_ver" "$required_ver" | sort -V | tail -1)"
        if [[ "$newest" != "$installed_ver" ]]; then
            qt_mismatch=1
        fi
    fi
fi

# -------------------------------------------------------------- QML modules

qml_dirs=()
add_qml_dir() {
    local dir="$1"
    [[ -n "$dir" && -d "$dir" ]] || return 0
    local existing
    for existing in "${qml_dirs[@]:-}"; do
        [[ "$existing" == "$dir" ]] && return 0
    done
    qml_dirs+=("$dir")
}

if command -v qmake6 >/dev/null 2>&1; then
    add_qml_dir "$(qmake6 -query QT_INSTALL_QML 2>/dev/null || true)"
fi
if command -v qtpaths6 >/dev/null 2>&1; then
    add_qml_dir "$(qtpaths6 --qt-query QT_INSTALL_QML 2>/dev/null || true)"
fi
for var in QML_IMPORT_PATH QML2_IMPORT_PATH QML3_IMPORT_PATH; do
    if [[ -n "${!var:-}" ]]; then
        IFS=':' read -r -a extra_dirs <<<"${!var}"
        for dir in "${extra_dirs[@]}"; do
            add_qml_dir "$dir"
        done
    fi
done
for dir in \
    /usr/lib/qt6/qml \
    /usr/lib64/qt6/qml \
    /usr/lib/x86_64-linux-gnu/qt6/qml \
    /usr/lib/aarch64-linux-gnu/qt6/qml \
    /usr/lib/arm-linux-gnueabihf/qt6/qml \
    /usr/local/lib/qt6/qml; do
    add_qml_dir "$dir"
done

qml_checked=0
missing_qml=()
if [[ ${#qml_dirs[@]} -gt 0 ]]; then
    qml_checked=1
    for module in "${QML_MODULES[@]}"; do
        found=0
        for dir in "${qml_dirs[@]}"; do
            path="$dir/$module"
            if [[ -d "$path" ]] && [[ -n "$(ls -A "$path" 2>/dev/null)" ]]; then
                found=1
                break
            fi
        done
        [[ "$found" -eq 0 ]] && missing_qml+=("$module")
    done
fi

# ---------------------------------------------------------------- packages

os_id=""
os_like=""
if [[ -r /etc/os-release ]]; then
    os_id="$(awk -F= '$1 == "ID" { gsub(/"/, "", $2); print $2; exit }' /etc/os-release 2>/dev/null)"
    os_like="$(awk -F= '$1 == "ID_LIKE" { gsub(/"/, "", $2); print $2; exit }' /etc/os-release 2>/dev/null)"
fi

family=""
case " $os_id $os_like " in
    *" debian "* | *" ubuntu "* | *" linuxmint "* | *" pop "* | *" elementary "* | *" zorin "* | *" kali "* | *" raspbian "*)
        family="apt"
        ;;
    *" arch "* | *" archlinux "* | *" manjaro "* | *" endeavouros "* | *" garuda "* | *" artix "*)
        family="pacman"
        ;;
    *" fedora "* | *" rhel "* | *" centos "* | *" rocky "* | *" almalinux "* | *" nobara "*)
        family="dnf"
        ;;
    *" opensuse "* | *" suse "* | *" sles "*)
        family="zypper"
        ;;
esac

RUNTIME_PKGS=""
BUILD_PKGS=""
INSTALL_CMD=""
case "$family" in
    apt)
        RUNTIME_PKGS="libqt6quickcontrols2-6 libqt6quick6 libqt6quicktemplates2-6 libqt6qml6 \
qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
qml6-module-qtquick-templates qml6-module-qtquick-window qml6-module-qtquick-shapes \
qml6-module-qtqml qml6-module-qtqml-workerscript"
        BUILD_PKGS="build-essential cargo qt6-base-dev qt6-declarative-dev qt6-tools-dev qt6-l10n-tools"
        INSTALL_CMD="sudo apt install"
        ;;
    pacman)
        RUNTIME_PKGS="qt6-base qt6-declarative"
        BUILD_PKGS="base-devel rust qt6-base qt6-declarative qt6-tools"
        INSTALL_CMD="sudo pacman -S"
        ;;
    dnf)
        RUNTIME_PKGS="qt6-qtbase qt6-qtdeclarative"
        BUILD_PKGS="gcc gcc-c++ cargo qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qttools-devel"
        INSTALL_CMD="sudo dnf install"
        ;;
    zypper)
        RUNTIME_PKGS="libQt6Quick6 libQt6QuickControls2-6 libQt6QuickTemplates2-6 libQt6Qml6 qt6-declarative-imports"
        BUILD_PKGS="gcc gcc-c++ cargo qt6-base-devel qt6-declarative-devel qt6-tools-devel"
        INSTALL_CMD="sudo zypper install"
        ;;
esac

# ------------------------------------------------------------------ report

problem=0
say "==> checking runa-gui runtime dependencies: $bin"
if [[ "$loader_ok" -eq 0 ]]; then
    warn "could not inspect shared libraries (ldd is unavailable or the file is not a dynamic binary)"
fi
if [[ -n "$required_ver" ]]; then
    say "    built against Qt: $required_ver"
else
    warn "could not read the required Qt version from the binary"
fi
if [[ -n "$installed_ver" ]]; then
    say "    installed Qt:     $installed_ver"
elif [[ -n "$qt_core" ]]; then
    say "    installed Qt:     unknown ($qt_core)"
else
    say "    installed Qt:     not found"
fi

if [[ ${#missing_libs[@]} -gt 0 ]]; then
    warn "missing shared libraries: ${missing_libs[*]}"
    problem=1
fi
if [[ ${#missing_qml[@]} -gt 0 ]]; then
    warn "missing QML modules: ${missing_qml[*]}"
    problem=1
fi
if [[ "$qml_checked" -eq 0 ]]; then
    warn "Qt QML import directory not found; cannot verify QML modules"
fi
if [[ "$qt_mismatch" -eq 1 ]]; then
    problem=1
fi

if [[ "$problem" -eq 0 ]]; then
    say "==> ok: runa-gui dependencies are satisfied"
    exit 0
fi

cat >&2 <<EOF

error: runa-gui cannot start on this system as installed.
       The CLI (\`runa\`) does not use Qt and keeps working.
EOF

if [[ "$qt_mismatch" -eq 1 ]]; then
    cat >&2 <<EOF

  This binary was built against Qt ${required_ver:-6.x}, but this system has
  Qt ${installed_ver:-<unknown>}. A release binary only runs where the system Qt is
  at least that new, so installing Qt libraries alone will not fix it.
EOF
fi

if [[ ${#missing_libs[@]} -gt 0 || ${#missing_qml[@]} -gt 0 ]]; then
    if [[ -n "$RUNTIME_PKGS" ]]; then
        cat >&2 <<EOF

  Install the Qt 6 / QML runtime (detected: ${os_id:-unknown distro}):
      $INSTALL_CMD $RUNTIME_PKGS
EOF
    else
        cat >&2 <<EOF

  Install the Qt 6 runtime: Qt6Core, Qt6Gui, Qt6Qml, Qt6Quick,
  Qt6QuickControls2, Qt6QuickTemplates2 and the QML modules QtQuick/Controls,
  QtQuick/Templates, QtQuick/Layouts, QtQuick/Shapes, QtQuick/Window,
  QtQml/WorkerScript.
EOF
    fi
fi

cat >&2 <<EOF

  Use a Qt new enough for this build:
      export LD_LIBRARY_PATH=/path/to/Qt/${required_ver:-6.x}/gcc_64/lib
      export QML_IMPORT_PATH=/path/to/Qt/${required_ver:-6.x}/gcc_64/qml
      runa-gui

  Or build the GUI from source against the Qt of your distribution:
EOF
if [[ -n "$BUILD_PKGS" ]]; then
    cat >&2 <<EOF
      $INSTALL_CMD $BUILD_PKGS
EOF
fi
cat >&2 <<EOF
      git clone https://github.com/hexas1x/runamc.git
      cd runamc/gui && cargo build --release

  See the "GUI requirements" section of README.md for details.
EOF

exit 1
