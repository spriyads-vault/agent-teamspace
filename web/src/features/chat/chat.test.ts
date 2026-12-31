/** Checks how the newest page joins what is already on the screen. */
import { describe, expect, it } from 'vitest';
import type { Message } from '../../api/Message';
import { merge } from './log';

const page = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, n) => ({ id: String(from + n), seq: from + n }) as Message);
const seqs = (all: Message[]) => all.map((m) => m.seq);

describe('the messages on screen', () => {
  it('forget one that was deleted in a short room', () => {
    expect(seqs(merge({ all: page(1, 3), from: null, noMore: false }, page(2, 3)).all)).toEqual([2, 3]);
  });
  it('keep older pages when new messages arrive', () => {
    const all = merge({ all: page(1, 100), from: null, noMore: true }, page(42, 101));
    expect([all.all[0]?.seq, all.all.length, all.noMore]).toEqual([1, 101, true]);
  });
  it('start again instead of hiding a gap', () => {
    expect(merge({ all: page(1, 60), from: null, noMore: true }, page(90, 149))).toMatchObject({ noMore: false, all: { length: 60 } });
  });
});
