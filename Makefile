# Makefile for xfce-jp-cal
#
# Usage:
#   make              → debug build
#   make release      → release build
#   make install      → install to system (requires root / sudo)
#   make install-user → install to ~/.local (no root required)
#   make uninstall
#   make uninstall-user
#   make clean

CARGO        := cargo
PLUGIN_NAME  := xfce_jp_cal
SO_FILE      := libxfce_jp_cal.so
DESKTOP_FILE := data/xfce-jp-cal.desktop

# System-wide paths (matches existing Xfce4 installations)
DESTDIR      :=
PLUGIN_DIR   := $(DESTDIR)/usr/lib/xfce4/panel/plugins
DESKTOP_DIR  := $(DESTDIR)/usr/share/xfce4/panel/plugins

# Per-user paths (~/.local)
USER_PLUGIN_DIR  := $(HOME)/.local/lib/xfce4/panel/plugins
USER_DESKTOP_DIR := $(HOME)/.local/share/xfce4/panel/plugins

.PHONY: all debug release install install-user uninstall uninstall-user clean

all: debug

debug:
	$(CARGO) build

release:
	$(CARGO) build --release

install:
	@test -f target/release/$(SO_FILE) || { \
	  echo "エラー: target/release/$(SO_FILE) が見つかりません。先に 'make release' を実行してください。"; \
	  exit 1; \
	}
	install -Dm755 target/release/$(SO_FILE) $(PLUGIN_DIR)/$(SO_FILE)
	install -Dm644 $(DESKTOP_FILE) $(DESKTOP_DIR)/xfce-jp-cal.desktop
	@echo ""
	@echo "インストール完了。Xfceパネルを再起動してください:"
	@echo "  xfce4-panel -r"

install-user:
	@test -f target/release/$(SO_FILE) || { \
	  echo "エラー: target/release/$(SO_FILE) が見つかりません。先に 'make release' を実行してください。"; \
	  exit 1; \
	}
	install -Dm755 target/release/$(SO_FILE) $(USER_PLUGIN_DIR)/$(SO_FILE)
	install -Dm644 $(DESKTOP_FILE) $(USER_DESKTOP_DIR)/xfce-jp-cal.desktop
	@echo ""
	@echo "ユーザーインストール完了。Xfceパネルを再起動してください:"
	@echo "  xfce4-panel -r"

uninstall:
	rm -f $(PLUGIN_DIR)/$(SO_FILE)
	rm -f $(DESKTOP_DIR)/xfce-jp-cal.desktop
	@echo "アンインストール完了"

uninstall-user:
	rm -f $(USER_PLUGIN_DIR)/$(SO_FILE)
	rm -f $(USER_DESKTOP_DIR)/xfce-jp-cal.desktop
	@echo "ユーザーアンインストール完了"

clean:
	$(CARGO) clean
