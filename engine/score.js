// Platform independent reading state. Scene IDs outlive changes in narration length.
class StoryScore {
  constructor(book, save, requestedLanguage) {
    this.book = book;
    this.main = book.chapters;
    this.endings = book.routes.endings || [];
    this.chapters = this.main.concat(this.endings.filter(end => end.scenes));
    this.lines = [];
    this.locations = new Map();
    this.chapters.forEach((chapter, c) => {
      chapter.scenes.forEach((line, i) => {
        this.locations.set(line.id, {c, i, seq: this.lines.length});
        this.lines.push(line);
      });
    });
    this.gates = new Map((book.routes.choices || []).map(gate => [gate.after, gate]));
    if (!save || save.book_id !== book.id || save.version !== 1) save = {};
    this.lang = book.languages.find(lang => lang === requestedLanguage) ||
                book.languages.find(lang => lang === save.language) || book.languages[0];
    this.rate = [0.75, 1, 1.25, 1.5].includes(save.rate) ? save.rate : 1;
    this.muted = !!save.muted;
    this.continuous = save.continuous !== false;
    this.interactive = !!save.interactive && this.gates.size > 0;
    this.completed = new Set(this.endings.filter(end => (save.completed || []).includes(end.id)).map(end => end.id));
    this.slots = save.slots || {};
    this.preview = null;
    this.restore(this.slots[this.slot]);
  }

  get slot() { return this.interactive ? 'interactive' : 'original'; }
  get place() { return this.locations.get(this.scene.id); }
  get chapter() { return this.chapters[this.place.c]; }
  get finale() { return this.place.c >= this.main.length; }
  get last() { return this.place.i === this.chapter.scenes.length - 1; }
  get voice() { return this.scene.voice[this.lang]; }
  get gate() { return this.interactive && !this.preview && this.gates.get(this.scene.id); }
  get options() {
    return this.gate ? this.gate.options.filter(o => (o.requires || []).every(f => this.flags.has(f))) : [];
  }

  duration(line) {
    const v = line.voice[this.lang];
    return v.end_ms - v.start_ms;
  }

  text(value) {
    return value && (value[this.lang] || value.en || value[this.book.languages[0]]) || '';
  }

  snapshot() {
    return {
      scene:this.scene.id, at_ms:Math.round(this.time), waiting:this.waiting, finished:this.finished,
      flags:Array.from(this.flags), trail:this.trail.slice()
    };
  }

  save() {
    if (!this.preview) this.slots[this.slot] = this.snapshot();
    return {
      version:1, book_id:this.book.id, language:this.lang, continuous:this.continuous,
      muted:this.muted, rate:this.rate, interactive:this.interactive, slots:this.slots,
      completed:Array.from(this.completed)
    };
  }

  restore(position) {
    if (!position || !this.locations.has(position.scene)) position = {};
    this.flags = new Set(position.flags || []);
    this.trail = (position.trail || []).filter(p => this.gates.has(p.scene));
    this.enter(position.scene || this.lines[0].id, position.at_ms);
    this.waiting = !!position.waiting && !!this.gate;
    this.finished = !!position.finished && this.last;
    if (this.waiting || this.finished) this.time = this.duration(this.scene);
  }

  enter(id, time) {
    const target = this.locations.get(id);
    if (!target) throw new Error('Unknown scene ' + id);
    this.scene = this.lines[target.seq];
    this.time = Math.min(Math.max(0, time || 0), this.duration(this.scene));
    this.waiting = false;
    this.finished = false;
  }

  restart() {
    this.preview = null;
    this.restore(null);
  }

  setMode(interactive) {
    this.closePreview();
    this.save();
    this.interactive = interactive;
    this.restore(this.slots[this.slot]);
  }

  setLanguage(language) {
    if (!this.book.languages.includes(language)) return;
    const old = this.lang;
    const progress = this.time / this.duration(this.scene);
    this.lang = language;
    this.time = progress * this.duration(this.scene);
    const bookmarks = this.preview ? [this.preview] : [];
    const other = this.slots[this.interactive ? 'original' : 'interactive'];
    if (other) bookmarks.push(other);
    for (const saved of bookmarks) {
      const loc = this.locations.get(saved.scene);
      if (!loc) continue;
      const line = this.lines[loc.seq], v = line.voice[old];
      saved.at_ms = Math.round(saved.at_ms * this.duration(line) / (v.end_ms - v.start_ms));
    }
  }

  // A gate with only the empty, unconditional continuation never interrupts speech.
  mustChoose() {
    const opts = this.options;
    return opts.length > 1 || (opts.length === 1 && !!(opts[0].to || opts[0].end || (opts[0].set || []).length));
  }

  choose(option) {
    if (!this.waiting || !this.options.includes(option)) return;
    this.trail.push({scene:this.scene.id, flags:Array.from(this.flags)});
    for (const flag of option.set || []) this.flags.add(flag);
    this.waiting = false;
    if (option.end) {
      const final = this.endings.find(end => end.id === option.end);
      if (final.scenes) this.enter(final.scenes[0].id);
      else this.finish(option.end);
    } else if (option.to) {
      this.enter(option.to);
    } else {
      this.advance(true);
    }
  }

  undo() {
    if (this.preview) return this.closePreview();
    const previous = this.trail.pop();
    if (!previous) return;
    this.flags = new Set(previous.flags);
    this.enter(previous.scene);
    this.time = this.duration(this.scene);
    this.waiting = true;
  }

  finish(id) {
    this.finished = true;
    if (!this.preview && id) this.completed.add(id);
  }

  advance(confirmed) {
    this.time = this.duration(this.scene);
    if (!confirmed && this.mustChoose()) {
      this.waiting = true;
    } else if (!this.last) {
      this.enter(this.chapter.scenes[this.place.i + 1].id);
    } else if (this.finale || this.place.c === this.main.length - 1) {
      this.finish(this.finale ? this.chapter.id : this.book.routes.default_end);
    } else {
      this.enter(this.main[this.place.c + 1].scenes[0].id);
    }
  }

  viewEnding(end) {
    if (!this.completed.has(end.id)) return;
    if (!this.preview) {
      this.save();
      this.preview = this.snapshot();
    }
    this.enter((end.scenes || this.main[this.main.length - 1].scenes)[0].id);
  }

  closePreview() {
    if (this.preview) {
      this.restore(this.preview);
      this.preview = null;
    }
  }

  // Forward seeks stop at the first unanswered choice. Rewinding beyond a
  // previous fork restores that fork's original flags, including lost clues.
  seek(id, ms) {
    const dest = this.locations.get(id);
    if (!dest) return;
    if (this.preview && dest.c !== this.place.c) this.closePreview();
    const target = this.lines[dest.seq];
    if (this.interactive && !this.preview) {
      const low = this.place.seq;
      if (dest.c < this.main.length) {
        for (let i = low; i < dest.seq; i++) {
          const scene = this.lines[i];
          if (!this.gates.has(scene.id)) continue;
          this.enter(scene.id);
          if (this.mustChoose()) {
            this.time = this.duration(scene);
            this.waiting = true;
            return;
          }
        }
        while (this.trail.length && this.locations.get(this.trail[this.trail.length-1].scene).seq >= dest.seq) {
          this.flags = new Set(this.trail.pop().flags);
        }
      }
    }
    this.enter(target.id, ms);
    if (this.time >= this.duration(target)) this.advance(false);
  }

  timeline() {
    let total = 0;
    const passages = [], lines = [];
    const transition = scene => (scene.transition && scene.transition.ms) || 0;
    for (const line of this.chapter.scenes) {
      const at = total, speech = at + transition(line);
      total = speech + this.duration(line);
      const segment = {line, at, speech, end:total};
      lines.push(segment);
      if (!passages.length || passages[passages.length-1].line.passage !== line.passage) passages.push(segment);
    }
    return {total, lines, passages};
  }
}
