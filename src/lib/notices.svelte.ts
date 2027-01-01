// What just happened, said in one place on every screen. Anything in the app
// can call `notify`; Notices.svelte floats the messages over the bottom of the
// main pane, so nothing on screen moves when one arrives.
//
// At most one passing message and one problem show at a time. They don't
// replace each other: a routine "your folders changed" must not hide an error
// that hasn't been read.

export type NoticeTone = 'info' | 'warning' | 'error';

export interface NoticeAction {
  label: string;
  /** The keyboard shortcut for the same action, shown beside the label. */
  shortcut?: string;
  run: () => void | Promise<void>;
}

export interface NoticeInput {
  tone: NoticeTone;
  text: string;
  action?: NoticeAction;
  /** Messages about the same thing: a new one also clears the old one's error. */
  topic?: string;
}

export interface Notice extends NoticeInput {
  id: number;
}

/** How long a passing message stays. One with an action stays longer. */
export const PLAIN_MS = 6000;
export const ACTION_MS = 12000;

let nextId = 1;

class Notices {
  list = $state.raw<Notice[]>([]);

  show(n: NoticeInput): void {
    const passing = n.tone === 'info';
    const kept = this.list.filter(
      (x) => (x.tone === 'info') !== passing && !(n.topic && x.topic === n.topic),
    );
    // Problems first, so the passing message is always nearest the edge.
    const all = [...kept, { ...n, id: nextId++ }];
    this.list = all.sort((a, b) => Number(a.tone === 'info') - Number(b.tone === 'info'));
  }

  /** Drop messages about something that's being tried again. */
  clear(topic: string): void {
    this.list = this.list.filter((x) => x.topic !== topic);
  }

  dismiss(id: number): void {
    this.list = this.list.filter((x) => x.id !== id);
  }
}

export const notices = new Notices();
export const notify = (n: NoticeInput) => notices.show(n);
