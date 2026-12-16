// Shared reader. Platform adapters supply persistence, visibility and physical controls.
async function startStorybook(host) {
  const by = id => document.getElementById(id);
  const on = (id, type, fn) => by(id).addEventListener(type, fn);
  const root = document.documentElement, books = window.storyBooks;
  const voice = by('voice'), slider = by('seek'), caption = by('speech');
  const title = by('title'), modal = by('overlay'), library = by('leaves');
  const chapterLink = host.chapter;
  const params = host.params;
  const cacheKey = id => 'storybook.v1.' + id;
  const languages = {en:'English', zh:'中文', ja:'日本語'};
  const rates = [.75, 1, 1.25, 1.5];
  const translate = (zh,en,ja) => score.lang === 'zh' ? zh : score.lang === 'ja' ? ja : en;
  const text = obj => score.text(obj);
  const pad = i => String(i).padStart(2, '0');
  const clock = ms => Math.floor(ms / 60000) + ':' + pad(Math.floor(ms / 1000) % 60);
  const clamp = (n,max) => Math.max(0, Math.min(n,max));
  const stateLabel = (id,label) => {
    by(id).title = label;
    by(id).setAttribute('aria-label', label);
  };
  const button = (label, action) => {
    const node = document.createElement('button');
    node.textContent = label;
    node.addEventListener('click',action);
    return node;
  };

  let score, stage, cover, timeline, lastSave = 0;
  let playing = false, bridge = null, request = 0, silent = false, pending = false;
  let epoch = 0, transitionAt = 0, issued = 0, dragResume = false, dragging = false;
  let marked, menu = '', page = 0, cursor = 0, option = 0, resume = false, returnTo;
  let active = true, tipTimer, nextFX = 0, write = Promise.resolve(), revision = 0;
  let voiceTimeout = 0, idleFrame = 0, idleDraw = 0;
  const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const fx = new Set();

  function tip(msg) {
    clearTimeout(tipTimer);
    by('message').textContent = msg;
    by('message').hidden = false;
    tipTimer = setTimeout(() => { by('message').hidden = true; }, 3300);
  }

  function persist() {
    if (!score || dragging) return;
    const key = cacheKey(score.book.id), value = JSON.stringify(score.save());
    lastSave = performance.now();
    // Serialize asynchronous SDK writes so an old checkpoint cannot overtake a later choice.
    write = write.then(() => host.store(key, value)).catch(() => {});
  }

  function resize() {
    const height = window.innerHeight, width = window.innerWidth;
    const portrait = width <= 720 && width <= height;
    const full = root.classList.contains('full');
    const available = height - (host.inset || 0);
    const footer = height <= 520 ? 61 : full ? 82 : 220;
    const extra = !portrait && !host.hosted && height>520 && !by('decision').hidden ? by('decision').offsetHeight + 4 : 0;
    const target = host.hosted ? Math.min(width, height*16/9) :
      portrait ? width : Math.min(width*(full || height<=520 ? 1 : .95), Math.max(355, (available-footer-extra)*16/9));
    by('room').style.width = Math.min(width,target)+'px';
    root.style.setProperty('--u', by('stage').clientWidth/100+'px');
  }

  function localize() {
    const t = translate;
    root.lang = score.lang === 'zh' ? 'zh-CN' : score.lang;
    root.classList.toggle('solo',score.book.languages.length === 1);
    by('books').hidden = books.length === 1;
    by('books').textContent = '';
    for (const book of books) by('books').add(new Option(text(book.title),book.id));
    by('books').value = score.book.id;
    stateLabel('books',t('切换绘本','Change book','本を変更'));
    by('lang').hidden = score.book.languages.length === 1;
    by('lang').textContent = '';
    for (const lang of score.book.languages) by('lang').add(new Option(languages[lang] || lang, lang));
    by('lang').value = score.lang;
    by('pace').value = String(score.rate);
    by('modes').hidden = !score.gates.size;
    by('story').textContent = t('正篇','Story','本編');
    by('explore').textContent = t('互动','Adventure','分岐編');
    by('story').setAttribute('aria-pressed', String(!score.interactive));
    by('explore').setAttribute('aria-pressed', String(score.interactive));
    title.textContent = text(score.book.title);
    const appName = t('剪影戏','Shadow Theatre','影絵劇');
    by('app-name').textContent = appName;
    document.title = root.classList.contains('xhs') ? title.textContent : title.textContent + ' · ' + appName;
    by('author').textContent = text(score.book.author);
    by('jacket').classList.toggle('long', score.lang === 'en' || title.textContent.length > 6);
    by('jacket').classList.toggle('wide', title.textContent.length > 41);
    stateLabel('lang', t('语言','Language','言語'));
    stateLabel('pace', t('朗读速度','Reading speed','速度'));
    stateLabel('prev', t('上一段','Previous passage','前の段落'));
    stateLabel('next', t('下一段','Next passage','次の段落'));
    stateLabel('list', t('分段选看','Passages','段落'));
    stateLabel('library', t('目录','Chapters','目次'));
    stateLabel('seek', t('章节进度','Chapter position','再生位置'));
    stateLabel('close', t('关闭','Close','閉じる'));
    stateLabel('earlier', t('上一页','Previous page','前へ'));
    stateLabel('later', t('下一页','Next page','次へ'));
    by('wide').hidden = !host.fullscreen;
    stateLabel('more',menuName('settings'));
    by('about').textContent = menuName('credits');
    stateLabel('wide', t('全屏','Full screen','全画面'));
    by('restart').textContent = t('从头开始','Start over','最初から');
    by('inventory').textContent = t('全 '+score.main.length+' 章',score.main.length+' chapters','全'+score.main.length+'章');
    by('original').textContent = t('法文原文 ↗','French original ↗','フランス語原文 ↗');
    by('undo').textContent = t('回到上次选择','Last choice','前の選択へ');
    resize();
  }

  function captionLine() {
    const chars = Array.from(text(score.scene.text));
    by('name').textContent = text((score.book.speakers || {})[score.scene.speaker]);
    by('line').classList.toggle('long', chars.length > (score.lang === 'en' ? 66 : 28));
    marked = null;
    caption.textContent = '';
    let p = 0;
    for (const [first,last] of score.voice.words) {
      if (p < first) caption.appendChild(document.createTextNode(chars.slice(p,first).join('')));
      const span = document.createElement('span');
      span.textContent = chars.slice(first,last).join('');
      caption.appendChild(span);
      p = last;
    }
    if (p < chars.length) caption.appendChild(document.createTextNode(chars.slice(p).join('')));
  }

  function decision() {
    const panel = by('decision'), list = by('options'), prop = by('hotspot');
    list.textContent = '';
    option = 0; prop.hidden = true;
    panel.hidden = !score.waiting && !score.finished;
    if (panel.hidden) return;
    const t = translate;
    if (score.waiting) {
      by('prompt').textContent = text(score.gate.prompt);
      const choices = score.options;
      for (const item of choices) {
        list.appendChild(button(text(item.label), () => choose(item)));
      }
      const image = score.book.art.props[score.gate.prop];
      if (image && choices.length > 1) {
        prop.hidden = false;
        prop.classList.toggle('paired',score.scene.cast.length===2);
        prop.classList.toggle('west',score.scene.cast.length===1 && score.scene.cast[0].side==='right');
        prop.querySelector('img').src = image;
        prop.querySelector('span').textContent = text(choices[0].label);
        stateLabel('hotspot', text(choices[0].label));
      }
    } else {
      const end = score.endings.find(e => e.id === (score.finale ? score.chapter.id : score.book.routes.default_end));
      const label = t('全书完','The end','おしまい');
      by('prompt').textContent = end ? label + ' · ' + text(end.title) : label;
      if (score.preview) list.appendChild(button(t('回到书中','Return to book','本に戻る'),back));
      else {
        if (score.trail.length) list.appendChild(button(by('undo').textContent,back));
        list.appendChild(button(by('restart').textContent, restart));
      }
      if (score.endings.length) list.appendChild(button(galleryLabel(), () => showMenu('gallery')));
    }
    selectOption(0);
  }

  function galleryLabel() {
    return translate('结局','Endings','結末') + ' ' + score.completed.size + '/' + score.endings.length;
  }

  function controls() {
    const t = translate, paused = !playing;
    const playLabel = playing ? t('暂停','Pause','一時停止') :
      score.finished ? t('重播','Replay','再生') : score.waiting ? t('重听','Listen again','もう一度') :
      cover && score.place.seq === 0 && !score.time ? t('开幕','Begin','開幕') : t('继续','Resume','再開');
    by('curtain').dataset.state = score.finished || score.waiting ? 'waiting' : playing ? 'playing' : cover ? 'cover' : 'paused';
    by('label').textContent = '▶  ' + playLabel;
    for (const id of ['go','curtain']) stateLabel(id,playLabel);
    by('symbol').setAttribute('d', paused ? 'M6 3L21 12 6 21Z' : 'M6 4h4v16H6ZM14 4h4v16h-4Z');
    by('sound').setAttribute('aria-pressed', String(!score.muted && !silent));
    by('sound').querySelector('span').textContent = silent ? t('重试','Retry','再試行') :
      score.muted ? t('静音','Muted','消音') : t('配音','Voice','音声');
    stateLabel('sound',silent ? t('重试配音','Retry voice','音声を再試行') :
      score.muted ? t('打开配音','Unmute','音声オン') : t('静音','Mute','消音'));
    by('flow').setAttribute('aria-pressed',String(score.continuous));
    by('flow').textContent = score.continuous ? t('连播','Continuous','連続') : t('逐章','Chapter','一章ずつ');
    by('gallery').hidden = !score.endings.length;
    by('gallery').textContent = galleryLabel();
    by('undo').hidden = !score.trail.length || !!score.preview;
    by('prev').disabled = !score.finale && score.place.seq === 0 && cover;
    by('next').disabled = score.waiting || score.finished;
    root.classList.toggle('choosing', !!(score.waiting || score.finished));
    by('room').classList.toggle('cover',cover);
    by('jacket').hidden = !cover;
    by('line').hidden = !!(cover || bridge);
    cancelAnimationFrame(idleFrame);
    if(cover && !reduceMotion && active && !menu) idleFrame=requestAnimationFrame(idle);
  }

  function refresh() {
    const t = translate;
    timeline = score.timeline();
    const chapter = score.chapter;
    const number = score.place.c + 1;
    by('chapter').textContent = score.finale ? t('尾声','Epilogue','終章') :
      t('第 '+number+' 章','Chapter '+number,'第'+number+'章');
    by('subtitle').textContent = text(chapter.title);
    by('jacket').classList.toggle('compact', text(chapter.title).length > (score.lang === 'en' ? 21 : 7));
    by('stage').dataset.scene=score.scene.id;
    by('stage').setAttribute('aria-label',text(score.book.title) + ' · ' + text(chapter.title));
    by('list').querySelector('span').textContent = text(chapter.title);
    by('library').querySelector('span').textContent = score.finale ? t('目录','Chapters','目次') :
      t('目录','Chapters','目次') + ' ' + pad(number)+' / '+score.main.length;
    by('original').hidden = !host.links || !chapter.source || !/^https:\/\//.test(chapter.source);
    if (!by('original').hidden) by('original').href = chapter.source;
    slider.max = String(timeline.total);
    by('ticks').textContent = '';
    for (const passage of timeline.passages.slice(1)) {
      const mark = document.createElement('i');
      mark.style.left = passage.at/timeline.total*100 + '%';
      by('ticks').appendChild(mark);
    }
    captionLine();
    decision();
    controls();
    resize();
    stage.prepare(score.scene);
    const next = score.lines[score.place.seq+1];
    if (next) stage.prepare(next);
    draw();
  }

  function idle(now) {
    if(!cover || playing || !active || menu) return;
    if(now-idleDraw>64){idleDraw=now;draw()}
    idleFrame=requestAnimationFrame(idle);
  }

  function draw() {
    if (!score) return;
    const item = timeline.lines[score.place.i];
    let position = score.time + item.speech;
    if (cover) {
      const poster = score.book.poster;
      const show = poster && score.book.art.actors[poster];
      stage.draw({bg:score.book.cover || score.chapter.bg, cast:show ? [{
        id:poster, action:'idle', side:'right', mood:'delight', at_ms:0, duration_ms:4000
      }] : [], focus:poster},idleDraw%4000,4000,true,'cut',0);
      position = item.at;
    } else if (bridge) {
      const fraction = transitionAt / bridge.ms;
      const outgoing = fraction < .5;
      const frame = outgoing ? bridge.from : score.scene;
      const duration = score.duration(frame);
      const amount = Math.sin(Math.PI * fraction);
      stage.draw(frame, outgoing ? duration : 0, duration, false, bridge.type, amount);
      position = item.at + transitionAt;
    } else {
      stage.draw(score.scene,score.time,score.duration(score.scene),false,'cut',0);
      const words = score.voice.words;
      let current = null;
      for (let i=0;i<words.length && score.time>=words[i][2];i++) {
        if (score.time < words[i][3]) { current = caption.children[i]; break; }
      }
      if (marked !== current) {
        if (marked) marked.classList.remove('lit');
        if (current) current.classList.add('lit');
        marked = current;
      }
    }
    if (!dragging) {
      slider.value = String(Math.round(position));
      slider.style.setProperty('--pos', position/timeline.total*100+'%');
      by('clock').textContent = clock(position)+' / '+clock(timeline.total);
      slider.setAttribute('aria-valuetext',by('clock').textContent);
    }
  }

  function hush() {
    issued++;
    clearTimeout(voiceTimeout);
    pending = false;
    voice.pause();
    for (const sound of fx) sound.pause();
    fx.clear();
  }

  function pause(save) {
    cancelAnimationFrame(request);
    playing = false;
    hush();
    controls();
    if (save !== false) persist();
  }

  function playVoice() {
    const line = score.voice;
    const token = ++issued;
    nextFX = 0;
    const cues = score.scene.sfx || [];
    while (nextFX < cues.length && cues[nextFX].at_ms + 70 < score.time) nextFX++;
    if (silent) { epoch = performance.now() - score.time / score.rate; return; }
    pending = true;
    function fail() {
      if (token !== issued || !playing) return;
      clearTimeout(voiceTimeout);
      issued++;
      silent = true;
      pending = false;
      voice.pause();
      epoch = performance.now() - score.time / score.rate;
      tip(translate('声音不可用，可点配音重试','Sound unavailable. Tap Voice to retry.','音声を再試行してください'));
      controls();
    }
    clearTimeout(voiceTimeout);
    voiceTimeout = setTimeout(fail, 8000);
    voice.onerror = fail;
    if (voice.getAttribute('src') !== line.file) {
      voice.src = line.file;
      voice.load();
    }
    function begin() {
      if (token !== issued || !playing) return;
      try {
        const ms = line.start_ms + score.time;
        if (Math.abs(voice.currentTime*1000 - ms)>12 || voice.paused) voice.currentTime = ms/1000;
        voice.playbackRate = score.rate;
        voice.muted = score.muted;
        const attempt = voice.play();
        const ready = () => {
          if (token !== issued) return;
          clearTimeout(voiceTimeout);
          pending = false;
        };
        if (attempt) attempt.then(ready, fail);
        else ready();
      } catch (e) { fail(); }
    }
    if (!voice.readyState && line.start_ms + score.time > 0) {
      voice.addEventListener('loadedmetadata',begin,{once:true});
    } else begin();
  }

  function tick(now) {
    if (!playing) return;
    if (bridge) {
      transitionAt = clamp((now - epoch)*score.rate, bridge.ms);
      if (transitionAt >= bridge.ms) {
        bridge = null;
        controls();
        playVoice();
      }
    } else if (!pending) {
      const duration = score.duration(score.scene);
      score.time = clamp(silent ? (now-epoch)*score.rate :
        voice.ended ? duration : voice.currentTime*1000-score.voice.start_ms, duration);
      const cues = score.scene.sfx || [];
      while (nextFX < cues.length && score.time >= cues[nextFX].at_ms) {
        const cue = cues[nextFX++];
        if (score.muted || silent || !score.book.sounds[cue.id]) continue;
        const sound = new Audio(score.book.sounds[cue.id]);
        fx.add(sound);
        sound.volume = clamp(cue.volume,1);
        sound.playbackRate = score.rate;
        sound.onended = sound.onerror = () => fx.delete(sound);
        const effect = sound.play();
        if (effect) effect.catch(() => fx.delete(sound));
      }
      if (score.time >= duration) {
        const from = score.scene, boundary = score.last;
        score.advance(false);
        if (score.finished || score.waiting) {
          pause();refresh();return;
        }
        if (boundary && !score.continuous) {
          pause();cover = true;refresh();return;
        }
        const via = score.scene.transition;
        const continuous = (!via || via.type==='cut') && score.voice.file===from.voice[score.lang].file;
        if (!continuous) hush();
        if (!boundary && continuous) {
          refresh();persist();playVoice();
        } else {
          playScene(from);return;
        }
      }
    }
    draw();
    if (now - lastSave >= 2400) persist();
    request = requestAnimationFrame(tick);
  }

  function playScene(previous) {
    pause(false);
    cover = false;
    playing = true;
    const via = score.scene.transition;
    bridge = previous && via && via.ms && via.type !== 'cut' ? {from:previous,type:via.type,ms:via.ms} : null;
    transitionAt = 0;
    refresh();
    persist();
    if (bridge) epoch = performance.now();
    else playVoice();
    request = requestAnimationFrame(tick);
  }

  function toggle() {
    if (playing) { pause(); return; }
    if (score.waiting || score.finished) {
      score.enter(score.scene.id);
      playScene();return;
    }
    if (bridge) {
      playing = true;
      epoch = performance.now()-transitionAt/score.rate;
      controls();
      request = requestAnimationFrame(tick);
      return;
    }
    playScene();
  }

  function changed(run) {
    pause(false);
    bridge = null;
    cover = false;
    if (run && !score.waiting && !score.finished) playScene();
    else { refresh();persist(); }
  }

  function choose(item) {
    const from = score.scene;
    score.choose(item);
    if (score.finished) changed(false);
    else playScene(from);
  }

  function back() {
    if (!score.preview && !score.trail.length) return;
    score.undo();changed(false);
  }

  function restart() {
    score.restart();changed(true);
  }

  function setMode(interactive) {
    if (interactive === score.interactive) return;
    score.setMode(interactive);
    changed(false);
    cover = !score.waiting && !score.finished;
    controls();draw();
  }

  function language(lang) {
    score.setLanguage(lang);localize();
    const front = cover;
    changed(playing);
    if (front) { cover=true;controls();draw(); }
  }

  function speed(rate) {
    score.rate = rate;
    by('pace').value = String(rate);
    if (playing && bridge) epoch = performance.now() - transitionAt/rate;
    voice.playbackRate = rate;
    for (const sound of fx) sound.playbackRate = rate;
    persist();
  }

  function mute() {
    if (silent) {
      silent = false;score.muted = false;
      if (!score.waiting && !score.finished) { voice.removeAttribute('src');playScene(); }
    } else {
      score.muted = !score.muted;
      voice.muted = score.muted;
      for (const sound of fx) sound.muted = score.muted;
    }
    controls();persist();
  }

  function seek(line,ms,play) {
    score.seek(line.id,ms);
    changed(play);
  }

  function passage(delta) {
    if (score.waiting || score.finished) return;
    let i = timeline.passages.filter(part => part.at <= Number(slider.value)).length-1;
    i = Math.max(0,i);
    if (delta < 0 && Number(slider.value)-timeline.passages[i].at > 3000) delta = 0;
    const item = timeline.passages[i+delta];
    if (item) seek(item.line,0,true);
    else {
      const next = score.place.c + delta;
      if (!score.finale && next>=0 && next<score.main.length) {
        const scenes = score.main[next].scenes;
        const line = delta > 0 ? scenes[0] : scenes.find(l => l.passage === scenes[scenes.length-1].passage);
        seek(line,0,true);
      } else if (delta<0) seek(score.chapter.scenes[0],0,true);
    }
  }

  function selectOption(index) {
    const options = by('options').children;
    if (!options.length) return;
    option = (index + options.length) % options.length;
    Array.from(options).forEach((node,i) => node.classList.toggle('selected', i===option));
  }
  function closeMenu(continuePlay) {
    modal.hidden = true;
    menu = '';
    if (!host.hosted && returnTo && returnTo.focus) returnTo.focus({preventScroll:true});
    if (continuePlay && resume && active) toggle();
    else controls();
  }
  function menuName(which) {
    const t=translate;
    return {
      chapters:t('章节目录','Chapters','目次'), passages:t('分段选看','Passages','段落'),
      credits:t('版权与署名','Credits','クレジット'),
      gallery:t('结局图鉴','Endings','結末一覧'), settings:t('阅读菜单','Reading menu','読書メニュー')
    }[which];
  }
  function settings() {
    const item=(label,action)=>({label,action});
    const t=translate;
    const rows=[
      item(menuName('chapters'),()=>showMenu('chapters')),
      item(menuName('passages'),()=>showMenu('passages')),
      item(t('从头重读','Restart','最初から読む'),restart),
      item(t('播放速度','Speed','速度')+' · '+score.rate+'×',()=>speed(rates[(rates.indexOf(score.rate)+1)%rates.length])),
      item(by('flow').textContent,()=>by('flow').click())
    ];
    if(score.gates.size) rows.unshift(item(score.interactive?t('切换到正篇','Read original','本編へ'):t('进入互动版','Enter adventure','分岐編へ'),()=>setMode(!score.interactive)));
    if(score.endings.length) rows.push(item(galleryLabel(),()=>showMenu('gallery')));
    if(score.trail.length||score.preview)rows.push(item(by('undo').textContent,back));
    if(books.length>1)rows.push(item(t('切换绘本','Next book','本を変更'),()=>load(books[(books.indexOf(score.book)+1)%books.length])));
    rows.push(item(menuName('credits'),()=>showMenu('credits')));
    return rows;
  }
  function entries() {
    if(menu==='credits')return [];
    if(menu==='settings')return settings();
    if(menu==='chapters')return score.main.map((ch,i)=>({
      label:text(ch.title), hint:text(ch.place),time:clock(ch.scenes.reduce((n,l)=>n+score.duration(l)+l.transition.ms,0)),
      picture:ch.bg,current:ch===score.chapter,chapter:i+1,action:()=>seek(ch.scenes[0],0,true)
    }));
    if(menu==='passages')return timeline.passages.map(p=>({
      label:text(p.line.text), time:clock(p.at),current:p.line.passage===score.scene.passage,action:()=>seek(p.line,0,true)
    }));
    return score.endings.map(item=>{
      const opened=score.completed.has(item.id);
      return {
        label:opened ? text(item.title) : translate('未发现','Undiscovered','未発見'),
        hint:opened ? translate('重温结局','Replay ending','結末を見る') : trailHint(item),
        picture:opened?item.bg:null,locked:!opened,action:()=>{score.viewEnding(item);changed(true);}
      };
    });
  }
  function trailHint(item) {
    const t=translate;
    const gates=score.book.routes.choices || [];
    let gate=gates.find(x=>x.options.some(o=>o.end===item.id));
    if(gate) {
      const dest=gate.options.find(o=>o.end===item.id);
      const missing=(dest.requires || []).find(flag=>!score.flags.has(flag));
      if(missing)gate=gates.find(x=>x.options.some(o=>(o.set||[]).includes(missing))) || gate;
    }
    if(!gate)return t('读完正篇','Finish the story','本編を読み終える');
    const n=score.locations.get(gate.after).c+1;
    return t('回看第 '+n+' 章','Revisit chapter '+n,'第'+n+'章を読み返す');
  }
  const perPage = () => window.innerHeight < 520 ? 6 : 10;
  function showMenu(which) {
    if (!menu) {
      resume = playing;
      pause();
      returnTo = document.activeElement;
    }
    menu = which;
    const current = entries().findIndex(e => e.current);
    page = Math.floor(Math.max(0,current)/perPage());
    drawMenu(Math.max(0,current)%perPage());
    modal.hidden = false;
    focusMenu(cursor);
  }
  function focusMenu(index) {
    const nodes = library.children;
    if (!nodes.length) return;
    cursor = (index + nodes.length) % nodes.length;
    Array.from(nodes).forEach((b,i)=>b.classList.toggle('selected',i===cursor));
    const selected=nodes[cursor];
    if(!host.hosted)selected.focus({preventScroll:true});
    if (!modal.hidden) {
      const box=by('menu').getBoundingClientRect(),row=selected.getBoundingClientRect();
      if(row.bottom>box.bottom-12||row.top<box.top+12) selected.scrollIntoView({block:'nearest'});
    }
  }
  function drawMenu(index) {
    const rows=entries(), count=perPage(), pages=Math.max(1,Math.ceil(rows.length/count));
    by('credits').hidden=menu!=='credits';
    page=clamp(page,pages-1);
    cursor=index;
    by('menuTitle').textContent=menuName(menu);
    by('edition').textContent=text(score.book.title);
    library.textContent='';
    rows.slice(page*count,(page+1)*count).forEach((item,i)=>{
      const b=button('',()=>{
        if(item.locked)return;
        closeMenu(false);
        item.action();
      });
      b.innerHTML='<b></b><span><strong></strong><small></small></span><time></time>';
      b.querySelector('b').textContent=pad(page*count+i+1);
      b.querySelector('strong').textContent=item.label;
      b.querySelector('small').textContent=item.hint || '';
      b.querySelector('time').textContent=item.time || '';
      if(item.picture && score.book.art.backgrounds[item.picture]) {
        const img=new Image();
        img.src=score.book.art.backgrounds[item.picture];
        img.alt='';
        b.insertBefore(img,b.querySelector('span'));
      }
      if(item.chapter)b.dataset.chapter=item.chapter;
      if(item.current)b.setAttribute('aria-current','true');
      if(item.locked)b.setAttribute('aria-disabled','true');
      library.appendChild(b);
    });
    by('earlier').disabled=page===0;
    by('later').disabled=page===pages-1;
    by('page').textContent=(page+1)+' / '+pages;
    by('page').parentNode.hidden=pages<=1;
    by('menu').scrollTop=0;
  }
  function pageTurn(delta) {
    page+=delta;
    drawMenu(0);
    focusMenu(0);
  }

  function command(key) {
    if(!score||!active)return;
    const delta=['right','down','r1'].includes(key)?1:-1;
    if(menu) {
      if(menu==='credits') {
        if(key==='up'||key==='down')by('menu').scrollTop+=112*delta;
        else if(key==='a'||key==='b'||key==='start')closeMenu(true);
        return;
      }
      if(key==='a')library.children[cursor].click();
      else if(key==='l1'||key==='r1')pageTurn(delta);
      else if(['left','right','up','down'].includes(key))focusMenu(cursor+delta);
      else if(key==='b'||key==='start')closeMenu(true);
      return;
    }
    if(key==='b')showMenu('settings');
    else if(key==='start')showMenu('chapters');
    else if(key==='select')back();
    else if(key==='x') {
      const langs = score.book.languages;
      language(langs[(langs.indexOf(score.lang)+1)%langs.length]);
    } else if (key==='y')mute();
    else if (score.waiting||score.finished) {
      if(key==='a')by('options').children[option].click();
      else if(['left','right','up','down'].includes(key))selectOption(option+delta);
    } else if (key==='a')toggle();
    else if(key==='l1'||key==='r1')passage(delta);
    else if(key==='left'||key==='right') {
      const dest = score.lines[score.place.seq+delta];
      const loc=dest && score.locations.get(dest.id);
      if(loc&&(score.finale?loc.c===score.place.c:loc.c<score.main.length))seek(dest,0,playing);
    } else if(key==='up'||key==='down'){
      speed(rates[(rates.indexOf(score.rate)-delta+rates.length)%rates.length]);
      tip(score.rate+'×');
    }
  }

  async function load(book, initial) {
    const token=++revision;
    if(score){pause();closeMenu(false);}
    await write;
    let save;
    try { save = JSON.parse(await host.read(cacheKey(book.id))); } catch(e) { save = null; }
    if(token!==revision)return;
    const lang=initial && params ? params.get('lang') : '';
    try { score=new StoryScore(book,save,lang); }
    catch(e) { score=new StoryScore(book,null,lang); }
    bridge=null;
    cover=!score.waiting&&!score.finished;
    if(initial&&chapterLink&&score.main[+chapterLink[1]-1]) {
      if(score.interactive)score.setMode(false);
      const chapter=score.main[+chapterLink[1]-1];
      score.enter((chapter.scenes.find(x=>x.passage===+chapterLink[2])||chapter.scenes[0]).id);
      cover=!chapterLink[2];
    }
    stage=new PaperStage(by('canvas'),book,()=>{if(score.book===book&&!playing)draw()});
    localize();refresh();
  }

  function beginSeek() {
    if(!dragging) {
      dragging=true;dragResume=playing;pause(false);
    }
    const position=Number(slider.value);
    const preview=timeline.lines.find(segment=>segment.end>position)||timeline.lines[timeline.lines.length-1];
    const ms=clamp(position-preview.speech,score.duration(preview.line));
    // Scrubbing previews only the image. Flags and decisions change on release.
    stage.draw(preview.line,ms,score.duration(preview.line),false,'cut',0);
    by('line').hidden=by('jacket').hidden=true;
    slider.style.setProperty('--pos',position/timeline.total*100+'%');
    by('clock').textContent=clock(position)+' / '+clock(timeline.total);
    slider.setAttribute('aria-valuetext',by('clock').textContent);
  }
  function finishSeek(){
    if(!dragging)return;
    dragging=false;
    const position=Number(slider.value);
    const item=timeline.lines.find(segment=>segment.end>position)||timeline.lines[timeline.lines.length-1];
    seek(item.line,Math.max(0,position-item.speech),dragResume);
  }
  on('go','click',toggle);
  on('curtain','click',toggle);
  on('hotspot','click',()=>{if(score.waiting)choose(score.options[0]);});
  on('seek','input',beginSeek);
  for (const event of ['change','blur','pointercancel']) on('seek',event,finishSeek);
  on('prev','click',()=>passage(-1));
  on('next','click',()=>passage(1));
  on('list','click',()=>showMenu('passages'));
  on('library','click',()=>showMenu('chapters'));
  on('gallery','click',()=>showMenu('gallery'));
  on('more','click',()=>showMenu('settings'));
  on('about','click',()=>showMenu('credits'));
  on('restart','click',restart);
  on('undo','click',back);
  on('story','click',()=>setMode(false));
  on('explore','click',()=>setMode(true));
  on('sound','click',mute);
  on('lang','change',()=>language(by('lang').value));
  on('books','change',()=>load(books[by('books').selectedIndex],false));
  on('pace','change',()=>speed(Number(by('pace').value)));
  on('flow','click',()=>{score.continuous=!score.continuous;controls();persist()});
  on('wide','click',()=>{if(host.fullscreen)host.fullscreen(resize)});
  on('earlier','click',()=>pageTurn(-1));
  on('later','click',()=>pageTurn(1));
  on('close','click',()=>closeMenu(true));
  on('overlay','click',event=>{if(event.target===modal)closeMenu(true)});
  window.addEventListener('resize',()=>{
    if(!score)return;
    resize();
    if(menu) {drawMenu(0);focusMenu(0)}
  });
  function visibility(visible) {
    active=visible;
    if(!visible&&score){resume=false;pause()}
    else if(visible&&score)controls();
  }
  document.addEventListener('visibilitychange',()=>visibility(!document.hidden));
  window.addEventListener('pagehide',()=>visibility(false));
  window.addEventListener('pageshow',()=>visibility(true));
  if(host.ready)await host.ready;
  const requested=params&&params.get('book');
  await load(books.find(book=>book.id===requested)||books[0],true);
  host.listen(command,visibility,resize);
  by('room').dataset.ready = 'true';
}
