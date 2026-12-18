// The panel indicator: a status icon whose menu shows the state, starts and stops dictation, lists the
// recent dictations (click one to copy it), and opens the app. Stock GNOME has no tray, so this is the
// tray for GNOME. The menu's content is menu.js (tested by node); this file only draws it.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {buildMenu, RECENT_MAX} from './menu.js';

export const VoicioIndicator = GObject.registerClass(
class VoicioIndicator extends PanelMenu.Button {
    _init(dir) {
        super._init(0.0, 'Voicio', false);
        this._dir = dir;
        this._state = 'offline';
        this._info = null;
        this._recents = null;
        this._proxy = null;
        this._icon = new St.Icon({style_class: 'system-status-icon'});
        this.add_child(this._icon);
        this._setIcon();
        this._openId = this.menu.connect('open-state-changed', (_m, open) => {
            if (open)
                this._refresh();
        });
        this._render();
    }

    // The agent's proxy (null while it is not running).
    setProxy(proxy) {
        this._proxy = proxy;
        this._state = proxy ? 'idle' : 'offline';
        this._info = null;
        this._recents = null;
        this._setIcon();
        this._render();
    }

    setState(state) {
        this._state = state;
        this._setIcon();
        if (this.menu.isOpen)
            this._render();
    }

    _setIcon() {
        const name = this._state === 'listening' ? 'voicio-listening-symbolic.svg' : 'voicio-symbolic.svg';
        this._icon.gicon = Gio.FileIcon.new(Gio.File.new_for_path(GLib.build_filenamev([this._dir, 'icons', name])));
        this._icon.opacity = this._state === 'offline' ? 110 : 255;
    }

    // Opening the menu asks the agent for the freshest state: nothing is polled while it is closed.
    _refresh() {
        const proxy = this._proxy;
        if (!proxy)
            return;
        proxy.MenuInfoRemote((reply, error) => {
            if (proxy !== this._proxy)
                return;
            if (error) { // an agent from before the menu existed: status and start/stop only
                this._info = null;
                this._recents = null;
                this._render();
                return;
            }
            const [historyOn, paused, updateLine, notesUrl, version] = reply;
            this._info = {historyOn, paused, updateLine, notesUrl, version};
            proxy.MeetingActiveRemote((r, e) => {
                if (proxy !== this._proxy || e)
                    return; // an agent without meeting notes: the menu simply has no meeting items
                this._info = {...this._info, meeting: r[0]};
                this._render();
            });
            if (!historyOn) {
                this._recents = [];
                this._render();
                return;
            }
            proxy.RecentRemote(RECENT_MAX, (r, e) => {
                if (proxy !== this._proxy)
                    return;
                this._recents = e ? [] : r[0];
                this._render();
            });
        });
        this._render();
    }

    _render() {
        this.menu.removeAll();
        for (const item of buildMenu({state: this._state, info: this._info, recents: this._recents})) {
            if (item.kind === 'sep') {
                this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
                continue;
            }
            const row = new PopupMenu.PopupMenuItem(item.title, {reactive: item.kind === 'action' && item.enabled});
            if (item.kind === 'info') {
                row.setSensitive(false);
            } else {
                row.setSensitive(item.enabled);
                row.connect('activate', () => this._act(item));
            }
            this.menu.addMenuItem(row);
        }
    }

    _act({id, index}) {
        const p = this._proxy;
        if (!p)
            return;
        const ignore = () => {};
        switch (id) {
        case 'toggle': this._state === 'listening' ? p.StopRemote(ignore) : p.StartRemote(ignore); break;
        case 'cancel': p.CancelRemote(ignore); break;
        case 'copy':
            p.CopyRecentRemote(index, ignore);
            this._said('Copied');
            break;
        case 'open': p.OpenSettingsRemote(ignore); break;
        case 'history': p.OpenPageRemote('history', ignore); break;
        case 'settings': p.OpenPageRemote('settings', ignore); break;
        case 'meeting': p.ToggleMeetingRemote(ignore); break;
        case 'meetings': p.OpenPageRemote('meetings', ignore); break;
        case 'pause': p.SetPausedRemote(true, ignore); break;
        case 'resume': p.SetPausedRemote(false, ignore); break;
        case 'check': p.CheckUpdatesRemote(ignore); break;
        case 'notes': p.OpenReleaseNotesRemote(ignore); break;
        case 'quit': p.QuitRemote(ignore); break;
        }
    }

    // The menu closes on a click, so a copy says so on screen (the agent's own pill is not ours to draw).
    _said(text) {
        try {
            Main.osdWindowManager.show(-1, Gio.ThemedIcon.new('edit-copy-symbolic'), text, null);
        } catch (e) {
            Main.notify('Voicio', text);
        }
    }

    destroy() {
        if (this._openId)
            this.menu.disconnect(this._openId);
        this._openId = 0;
        this._proxy = null;
        super.destroy();
    }
});
