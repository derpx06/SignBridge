// The panel indicator's menu as pure data (no GNOME imports, so node can test it). It mirrors
// engine/crates/app/src/tray_menu.rs, which builds the tray menu on every other desktop.
// Items: {kind: 'info'|'action'|'sep', id, title, enabled, index}.

export const RECENT_MAX = 8;

export function statusLabel({state, paused}) {
    if (state === 'offline')
        return 'Not running';
    if (state === 'listening')
        return 'Listening…';
    if (state === 'finishing')
        return 'Tidying…';
    return paused ? 'Paused' : 'Ready';
}

// `info` is the agent's MenuInfo() reply, or null for an agent from before the menu existed (then
// only what such an agent can do is offered). `recents` are the previews Recent() returned.
export function buildMenu({state, info, recents}) {
    const out = [];
    const info_ = t => out.push({kind: 'info', title: t});
    const act = (id, title, enabled = true, index) => out.push({kind: 'action', id, title, enabled, index});
    const sep = () => out.push({kind: 'sep'});
    const paused = !!info?.paused;
    const status = statusLabel({state, paused});
    info_(`Voicio: ${status}`);
    if (state === 'offline')
        return out;
    sep();
    act('toggle', state === 'listening' ? 'Stop dictation' : 'Start dictation', state === 'idle' && !paused || state === 'listening');
    if (state === 'listening' || state === 'finishing')
        act('cancel', 'Cancel');
    // `meeting` is undefined for an agent from before meeting notes existed: no meeting items then.
    if (info && info.meeting !== undefined) {
        act('meeting', info.meeting ? 'Stop meeting notes' : 'Start meeting notes', info.meeting || state === 'idle');
        act('meetings', 'Meeting notes…');
    }
    if (info) {
        sep();
        info_('Recent dictations');
        if (!info.historyOn) {
            info_('History is off — turn it on in Settings');
        } else if (!recents?.length) {
            info_('Nothing yet');
        } else {
            act('copy', 'Copy last', true, 0);
            recents.slice(0, RECENT_MAX).forEach((t, i) => act('copy', t, true, i));
        }
    }
    sep();
    act('open', 'Open Voicio');
    if (info) {
        act('history', 'History');
        act('settings', 'Settings…');
        act(paused ? 'resume' : 'pause', paused ? 'Resume dictation' : 'Pause dictation');
        sep();
        info_(`Voicio ${info.version} · ${info.updateLine}`);
        if (info.notesUrl)
            act('notes', 'Release notes…');
        act('check', 'Check for updates now', info.updateLine !== 'Checking for updates…');
        sep();
        act('quit', 'Quit Voicio');
    }
    return out;
}
