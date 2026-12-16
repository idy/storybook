'use strict';
// Run with node on source data or on the fully packaged books.js file.
const assert = require('node:assert/strict');
const fs = require('node:fs'), path = require('node:path'), vm = require('node:vm');
const project = path.resolve(__dirname,'../..');
const load = file => JSON.parse(fs.readFileSync(file,'utf8'));
const Score = vm.runInThisContext(fs.readFileSync(path.join(project,'engine/score.js'),'utf8')+'\nStoryScore');
const src = process.argv.slice(2);
assert(src.length, 'Pass at least one story directory or compiled books.js');

function booksFrom(name) {
  if (name.endsWith('.js')) {
    const scope = {window:{}};
    vm.runInNewContext(fs.readFileSync(name,'utf8'),scope);
    return JSON.parse(JSON.stringify(scope.window.storyBooks));
  }
  const book = load(path.join(name, 'book.json'));
  book.routes = book.routes ? load(path.join(name,book.routes)) : {};
  for (const ch of book.chapters.concat(book.routes.endings || [])) {
    if (ch.file) ch.scenes = load(path.join(name,ch.file)).scenes;
  }
  return [book];
}

function testBook(book) {
  const model = new Score(book);
  let lines = 0, marks = 0;
  for (const lang of book.languages) {
    model.setLanguage(lang);
    for (const chapter of model.chapters) {
      model.enter(chapter.scenes[0].id);
      const time = model.timeline();
      assert(time.total>0);
      for (const {line} of time.lines) {
        const words = line.voice[lang].words, str = Array.from(line.text[lang]);
        let edge=0, tail=0; lines++;
        assert(model.duration(line)>0);
        for (const [start,end,from,to] of words) {
          assert(start>=edge && end>start && end<=str.length, line.id+' '+lang+' word indexes');
          assert(from>=tail && from<to && to<=model.duration(line),line.id+' '+lang+' voice range');
          edge = end; tail = to; marks++;
        }
      }
    }
  }
  model.restart();
  for (const c of model.main) {
    for (const scene of c.scenes) {
      assert.equal(model.scene.id,scene.id);
      model.advance();
      assert(!model.waiting);
    }
  }
  assert(model.finished);
  const words = model.lines[0].voice[model.lang].words;
  model.restart();
  model.time = words.length ? words[0][2] : 35;
  const sample = JSON.parse(JSON.stringify(model.save()));
  const reader = new Score(book,sample);
  assert.equal(model.time,reader.time);
  const other = new Score(book,Object.assign(sample,{book_id:'unrelated-book'}));
  assert.equal(other.time,0);
  console.log(book.id, 'validated',lines,'lines and',marks,'marks across',book.languages.length,'languages');
  if (!reader.gates.size) return;

  const fixture = load(path.join(project,'tests/routes',book.id+'.json'));
  assert.equal(reader.endings.length,Object.keys(fixture).length);
  reader.setMode(true);
  const saved = reader.save();
  for (const ending of reader.endings) {
    let route = new Score(book, JSON.parse(JSON.stringify(saved)));
    route.restart();
    let steps=0;
    while (!route.finished && steps<route.lines.length + 1) {
      steps++;
      route.advance();
      if (!route.waiting) continue;
      const gate=route.gate;
      const pick = fixture[ending.id][gate.after];
      const item = gate.options[pick===undefined ? gate.options.length-1 : pick];
      assert(route.options.includes(item),gate.after+' '+ending.id+' unable to reach option');
      const oldFlags=Array.from(route.flags);
      const start=route.scene.id;
      route.choose(item);
      const checkpoint=JSON.parse(JSON.stringify(route.save()));
      route.undo();
      assert.deepEqual(Array.from(route.flags),oldFlags);
      assert.equal(route.scene.id,start);assert(route.waiting);
      route=new Score(book,checkpoint);
    }
    assert(route.finished, 'Did not stop for '+ending.id);
    assert.equal(route.finale?route.chapter.id:book.routes.default_end,ending.id);
    assert(route.completed.has(ending.id));
    const restored=new Score(book,JSON.parse(JSON.stringify(route.save())));
    assert(restored.finished && restored.completed.has(ending.id));
    const initial=restored.scene.id;
    restored.viewEnding(ending);
    assert(!restored.finished);
    for(let i=0; i<restored.chapter.scenes.length; i++) {
      restored.advance();
      assert(!restored.waiting, 'An ending preview must not reopen choices');
    }
    assert(restored.finished);
    restored.closePreview();
    assert.equal(restored.scene.id,initial);
    assert(restored.finished);
    restored.setMode(false);
    assert.equal(restored.scene.id,restored.lines[0].id);
    restored.setMode(true);
    assert(restored.finished);
  }
  console.log(book.id,'all',reader.endings.length,'endings, branch rollback, modes and save restore passed');
  if (book.id !== 'verne') return;

  reader.restart();
  const last = reader.main[reader.main.length-1].scenes[0].id;
  reader.seek(last,0);
  assert.equal(reader.scene.id,'c03s10');
  assert(reader.waiting);
  reader.choose(reader.options[0]);
  reader.seek(last,0);assert.equal(reader.scene.id,'c04s11');
  reader.seek('c01s01',0);assert.equal(reader.flags.size,0);assert.equal(reader.trail.length,0);
  const dual = Object.assign({},fixture.centre,fixture['library-below']);
  reader.restart();
  for(let step=0;step<reader.lines.length;step++) {
    reader.advance();
    if (!reader.waiting) continue;
    if (reader.scene.id==='c40s09') break;
    const pick=dual[reader.scene.id];
    reader.choose(pick===undefined ? reader.options[reader.options.length-1] : reader.gate.options[pick]);
  }
  assert.equal(reader.scene.id,'c40s09');
  assert.deepEqual(reader.options.map(o=>o.end),['library-below','centre','']);
  console.log('Both hidden endings are available at the same fork');
}

for (const name of src) for (const book of booksFrom(name)) testBook(book);
