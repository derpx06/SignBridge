// node --test engine/scripts/extension-harness/delivery.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import {keyvals, route} from '../../../gnome-extension/voicio@derpx06.github.io/delivery.js';

const base = {text: 'hi', delivered: false, moved: false, imFocus: true, sensitive: false};

test('focus unchanged: commit through the input method, else keys', () => {
    assert.equal(route(base), 'im');
    assert.equal(route({...base, imFocus: false}), 'keys');
});
test('focus moved: IM field only, never keystrokes, else clipboard', () => {
    assert.equal(route({...base, moved: true}), 'im');
    assert.equal(route({...base, moved: true, imFocus: false}), 'clipboard');
});
test('password fields never get dictated text', () => {
    assert.equal(route({...base, sensitive: true}), 'clipboard');
    assert.equal(route({...base, sensitive: true, moved: true}), 'clipboard');
});
test('a repeated Done or empty text is skipped', () => {
    assert.equal(route({...base, delivered: true}), 'skip');
    assert.equal(route({...base, delivered: true, moved: true, imFocus: false}), 'skip');
    assert.equal(route({...base, text: ''}), 'skip');
});
test('keyvals refuses a text with an unmappable character before anything is typed', () => {
    assert.deepEqual(keyvals('ab', c => c.charCodeAt(0)), [97, 98]);
    assert.equal(keyvals('a☃b', c => (c === '☃' ? 0 : c.charCodeAt(0))), null);
});
test('dedupe is a per-dictation flag, never a text comparison: identical text in a new dictation is delivered', () => {
    const first = route(base);
    const second = route({...base, delivered: false}); // `listening` reset the flag
    assert.equal(first, 'im');
    assert.equal(second, 'im');
});
