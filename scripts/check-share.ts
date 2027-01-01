// Checks the shared picture's layout and list. Run: npm run test:share
import assert from 'node:assert/strict';
import { MAX_SHOWN, SHAPES, defaultAxis, layoutRows, shareList, sharedFamilies, specimenText, type ShareShape } from '../src/lib/share';
import type { FaceSummary, FamilySummary } from '../src/lib/api';

const face = (id: string, subfamily: string, weight = 400, extra: Partial<FaceSummary> = {}) =>
  ({ id, subfamily, weight, italic: false, variable: false, variation: null, ...extra }) as FaceSummary;
const fam = (name: string, faces: FaceSummary[], representative = faces[0].id) =>
  ({ name, faces, representative }) as FamilySummary;
const library = [
  fam('Zed Sans', [face('z1', 'Regular'), face('z2', 'Bold', 700), face('z3', 'Black', 900)]),
  fam('anek Tamil', [face('a1', 'Regular', 400, { variable: true })]),
  fam('Other', [face('o1', 'Regular')]),
];
const shared = sharedFamilies(library, ['z2', 'z3', 'a1', 'not-here']);

assert.deepEqual(shared.map((f) => f.name), ['anek Tamil', 'Zed Sans'], 'only members, by name');
assert.equal(shared[1].face.id, 'z2', 'nearest to regular when the usual style is left out');
assert.equal(shared[1].styles, 'Bold, Black');
assert.equal(shared[0].styles, 'Variable');
assert.equal(
  shareList('Client', shared, new Set(['anek Tamil'])),
  'Client (2 fonts)\n\n- anek Tamil (Regular) https://fonts.google.com/specimen/anek+Tamil\n- Zed Sans (Bold, Black)\n',
);

for (const s of Object.keys(SHAPES) as ShareShape[]) {
  for (const n of [0, 1, 3, 8, 40]) {
    const l = layoutRows(s, n);
    assert.equal(l.rows + l.more, n);
    assert.ok(l.top + l.rows * l.row <= SHAPES[s].height - SHAPES[s].inset - 40, `${s} with ${n} clears the footer`);
  }
}
assert.equal(layoutRows('story', 1000).rows, MAX_SHOWN);

assert.equal(specimenText('Abc D', [[0x41, 0x7a]]), 'Abc D', 'a space needs no glyph');
assert.equal(specimenText('Icons', [[0x20, 0x22], [0xe000, 0xe001]]), '\ue000\ue001');
assert.equal(specimenText('Empty', []), '');
assert.equal(defaultAxis('"wght" 300, "wdth" 87.5', 'wdth'), 87.5);
assert.equal(defaultAxis('"wght" 300', 'wdth'), null);
assert.equal(defaultAxis(null, 'wght'), null);
console.log('ok');
