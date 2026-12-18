// node --test menu.test.mjs : the panel indicator's menu model.
import assert from 'node:assert/strict';
import {buildMenu, statusLabel, RECENT_MAX} from '../../../gnome-extension/voicio@derpx06.github.io/menu.js';

const info = {historyOn: true, paused: false, updateLine: "You're up to date", notesUrl: '', version: '0.9.0'};
const titles = items => items.filter(i => i.kind !== 'sep').map(i => i.title);
const find = (items, id) => items.filter(i => i.id === id);

// status
assert.equal(statusLabel({state: 'idle', paused: false}), 'Ready');
assert.equal(statusLabel({state: 'idle', paused: true}), 'Paused');
assert.equal(statusLabel({state: 'finishing'}), 'Tidying…');
assert.deepEqual(titles(buildMenu({state: 'offline'})), ['Voicio: Not running']);

// start / stop follow the state
assert.equal(find(buildMenu({state: 'idle', info, recents: []}), 'toggle')[0].title, 'Start dictation');
let m = buildMenu({state: 'listening', info, recents: []});
assert.equal(find(m, 'toggle')[0].title, 'Stop dictation');
assert.equal(find(m, 'cancel').length, 1);
assert.equal(find(buildMenu({state: 'finishing', info, recents: []}), 'toggle')[0].enabled, false);
assert.equal(find(buildMenu({state: 'idle', info: {...info, paused: true}, recents: []}), 'toggle')[0].enabled, false);
assert.equal(find(buildMenu({state: 'idle', info: {...info, paused: true}, recents: []}), 'resume').length, 1);

// meeting notes: offered only by agents that know them; stop stays available while recording
assert.equal(find(buildMenu({state: 'idle', info, recents: []}), 'meeting').length, 0);
m = buildMenu({state: 'idle', info: {...info, meeting: false}, recents: []});
assert.deepEqual([find(m, 'meeting')[0].title, find(m, 'meeting')[0].enabled], ['Start meeting notes', true]);
assert.equal(find(m, 'meetings').length, 1);
m = buildMenu({state: 'listening', info: {...info, meeting: false}, recents: []});
assert.equal(find(m, 'meeting')[0].enabled, false);
m = buildMenu({state: 'idle', info: {...info, meeting: true}, recents: []});
assert.equal(find(m, 'meeting')[0].title, 'Stop meeting notes');

// recents: order, cap, copy index
const rec = Array.from({length: 12}, (_, i) => `dictation ${i}`);
m = buildMenu({state: 'idle', info, recents: rec});
const copies = find(m, 'copy');
assert.equal(copies.length, RECENT_MAX + 1); // 'Copy last' + the list
assert.deepEqual([copies[0].title, copies[0].index], ['Copy last', 0]);
assert.deepEqual([copies[1].title, copies[1].index], ['dictation 0', 0]);
assert.deepEqual([copies[8].title, copies[8].index], ['dictation 7', 7]);

// history off: no text, no copy
m = buildMenu({state: 'idle', info: {...info, historyOn: false}, recents: ['secret']});
assert.ok(titles(m).includes('History is off — turn it on in Settings'));
assert.equal(find(m, 'copy').length, 0);
assert.ok(!titles(m).some(t => t.includes('secret')));
assert.ok(titles(buildMenu({state: 'idle', info, recents: []})).includes('Nothing yet'));

// updates
m = buildMenu({state: 'idle', info: {...info, updateLine: 'Version 0.10.0 available', notesUrl: 'https://github.com/derpx06/voicio/releases'}, recents: []});
assert.ok(titles(m).includes('Voicio 0.9.0 · Version 0.10.0 available'));
assert.equal(find(m, 'notes').length, 1);
assert.equal(find(buildMenu({state: 'idle', info, recents: []}), 'notes').length, 0);

// an agent from before the menu: no recents, no updates, no pause
m = buildMenu({state: 'idle', info: null, recents: null});
assert.deepEqual(titles(m), ['Voicio: Ready', 'Start dictation', 'Open Voicio']);

// no doubled or edge separators
for (const st of ['idle', 'listening', 'finishing'])
    for (const i of [null, info, {...info, historyOn: false}]) {
        const k = buildMenu({state: st, info: i, recents: ['a']}).map(x => x.kind);
        assert.notEqual(k[0], 'sep');
        assert.notEqual(k.at(-1), 'sep');
        assert.ok(!k.some((v, n) => v === 'sep' && k[n + 1] === 'sep'));
    }
console.log('menu model ok');
