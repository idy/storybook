use crate::player::Action;

pub fn local<'a>(lang: &str, zh: &'a str, en: &'a str, ja: &'a str) -> &'a str {
    match lang {
        "zh" => zh,
        "ja" => ja,
        _ => en,
    }
}

pub fn language(lang: &str) -> &str {
    match lang {
        "zh" => "中文",
        "en" => "English",
        "ja" => "日本語",
        s => s,
    }
}

pub fn action(lang: &str, option: Action) -> &'static str {
    use Action::*;
    let (zh, en, ja) = match option {
        Resume => ("回到剧场", "Back to the story", "劇場へ"),
        Mode => ("阅读方式", "Reading mode", "読み方"),
        Chapters => ("目录与选段", "Chapters & passages", "目次・場面"),
        Books => ("书架", "Bookshelf", "本棚"),
        Gallery => ("结局收藏", "Endings", "結末の記録"),
        Language => ("配音和字幕", "Voice & captions", "音声・字幕"),
        Speed => ("朗读速度", "Reading speed", "再生速度"),
        Mute => ("声音", "Sound", "音声"),
        Flow => ("章节连播", "Continue to next chapter", "次の章へ自動再生"),
        Restart => ("从头开始", "Read from the start", "最初から"),
        Guide => ("操作说明", "Controls", "操作方法"),
        Exit => ("保存并退出", "Save & exit", "保存して終了"),
    };
    local(lang, zh, en, ja)
}
pub fn mode(lang: &str, branch: bool) -> &'static str {
    if branch {
        local(lang, "互动探险", "Interactive", "分岐を選ぶ")
    } else {
        local(lang, "正篇阅读", "Story", "本編を読む")
    }
}
pub fn yes(lang: &str, on: bool) -> &'static str {
    if on {
        local(lang, "开启", "On", "オン")
    } else {
        local(lang, "关闭", "Off", "オフ")
    }
}
pub fn chapter(lang: &str, n: usize) -> String {
    match lang {
        "zh" => format!("第 {n} 章"),
        "ja" => format!("第{n}章"),
        _ => format!("Chapter {n}"),
    }
}
pub const GUIDE: [(&str, &str, [&str; 3]); 9] = [
    (
        "A",
        "Space / Enter",
        [
            "播放、暂停、确认选择",
            "Play, pause or confirm",
            "再生・一時停止・決定",
        ],
    ),
    (
        "B",
        "Backspace",
        ["阅读菜单、返回", "Menu or back", "メニュー・戻る"],
    ),
    (
        "<  >",
        "Left / Right",
        [
            "前后句、选择段落",
            "Previous / next line or passage",
            "前後の文・場面を選択",
        ],
    ),
    (
        "+",
        "Up / Down",
        [
            "调整语速、移动光标",
            "Speed or move selection",
            "再生速度・選択を移動",
        ],
    ),
    (
        "L  R",
        "Q / E",
        [
            "前后段落、翻页",
            "Previous / next passage or page",
            "前後の場面・ページ送り",
        ],
    ),
    ("X", "I", ["切换语种", "Change language", "言語を切替"]),
    ("Y", "U", ["切换静音", "Mute or unmute", "消音切替"]),
    (
        "Start",
        "P",
        ["目录与选段", "Chapters & passages", "目次・場面"],
    ),
    (
        "Select",
        "O",
        ["回到上一次选择", "Return to last choice", "前の分岐に戻る"],
    ),
];
