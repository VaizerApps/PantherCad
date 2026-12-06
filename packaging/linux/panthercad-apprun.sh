#!/bin/bash

APPDIR="${APPDIR:-$(dirname "$(readlink -f "$0")")}"
APP_ID="org.blackpanther.panthercad"

DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/panthercad"

INSTALL_DIR="$HOME/Applications"
INSTALL_FILE="$INSTALL_DIR/PantherCad.AppImage"
DESKTOP_FILE="$DATA_DIR/applications/$APP_ID.desktop"
MARKER="$CONFIG_DIR/appimage-integration"

ask_user() {
    if command -v kdialog >/dev/null 2>&1; then
        kdialog --title "PantherCad" --yesno "$1"
    elif command -v zenity >/dev/null 2>&1; then
        zenity --question --title="PantherCad" --text="$1"
    else
        return 2
    fi
}

integrate() {
    mkdir -p "$INSTALL_DIR" \
        "$DATA_DIR/applications" \
        "$DATA_DIR/icons/hicolor" \
        "$CONFIG_DIR" || return 1

    if [ "$APPIMAGE" != "$INSTALL_FILE" ]; then
        if [ -e "$INSTALL_FILE" ]; then
            ask_user "Lecseréled a korábban integrált PantherCad verziót?" \
                || return 1
        fi

        local tmp
        tmp=$(mktemp "$INSTALL_DIR/.panthercad.XXXXXX") || return 1
        if ! cp "$APPIMAGE" "$tmp" ||
           ! chmod 755 "$tmp" ||
           ! mv -f "$tmp" "$INSTALL_FILE"; then
            rm -f "$tmp"
            return 1
        fi
    fi

    cp -a "$APPDIR/usr/share/icons/hicolor/." \
        "$DATA_DIR/icons/hicolor/" || return 1

    local escaped
    escaped=$(printf '%s' "$INSTALL_FILE" |
        sed 's/[\\"]/\\&/g; s/[%]/%%/g')

    cat > "$DESKTOP_FILE" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PantherCad
GenericName=CAD alkalmazás
Comment=Műszaki rajzok készítése és szerkesztése
Exec="$escaped" %F
Icon=$APP_ID
Terminal=false
StartupNotify=true
StartupWMClass=$APP_ID
Categories=Graphics;Engineering;VectorGraphics;
MimeType=image/vnd.dxf;image/vnd.dwg;application/x-dxf;application/acad;
DESKTOP

    [ $? -eq 0 ] || return 1

    update-desktop-database "$DATA_DIR/applications" \
        >/dev/null 2>&1 || true

    if command -v kbuildsycoca5 >/dev/null 2>&1; then
        kbuildsycoca5 >/dev/null 2>&1 &
    fi

    if command -v kbuildsycoca6 >/dev/null 2>&1; then
        kbuildsycoca6 >/dev/null 2>&1 &
    fi

    printf 'integrated\n' > "$MARKER"
}

if [ -n "${APPIMAGE:-}" ] && [ -f "$APPIMAGE" ]; then
    if [ ! -f "$MARKER" ]; then
        ask_user "Szeretnéd hozzáadni a PantherCad alkalmazást a rendszer alkalmazásmenüjéhez?"
        answer=$?

        if [ "$answer" -eq 0 ]; then
            integrate || echo "A menüintegráció nem fejeződött be." >&2
        elif [ "$answer" -eq 1 ]; then
            mkdir -p "$CONFIG_DIR"
            printf 'declined\n' > "$MARKER"
        fi
    fi
fi

export PATH="$APPDIR/usr/bin:$PATH"
export LD_LIBRARY_PATH="$APPDIR/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

exec "$APPDIR/usr/bin/panthercad" "$@"
