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
        Resume => ("继续阅读", "Continue", "つづきから"),
        Mode => ("阅读方式", "Reading mode", "読み方"),
        Chapters => ("目录与选段", "Chapters & passages", "目次・場面"),
        Books => ("换一本书", "Change book", "本を選ぶ"),
        Gallery => ("结局收藏", "Endings", "結末の記録"),
        Language => ("配音和字幕", "Voice & captions", "音声・字幕"),
        Speed => ("朗读速度", "Reading speed", "再生速度"),
        Mute => ("声音", "Sound", "音声"),
        Flow => ("章节连播", "Auto-play chapters", "次の章へ自動再生"),
        Restart => ("从头开始", "Read from the start", "最初から"),
        Guide => ("按键说明", "Controls", "操作方法"),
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
            "播放、暂停、确定",
            "Play, pause, confirm",
            "再生・一時停止・決定",
        ],
    ),
    (
        "B",
        "Backspace",
        ["打开菜单、返回", "Menu or back", "メニュー・戻る"],
    ),
    ("START", "P", ["打开目录", "Open chapters", "目次を開く"]),
    (
        "X",
        "I",
        ["切换语言", "Change language", "言語を切り替える"],
    ),
    (
        "Y",
        "U",
        ["打开或关闭声音", "Sound on or off", "音声のオン・オフ"],
    ),
    (
        "LR",
        "Left / Right",
        ["前后换句、选段", "Line or passage", "文の移動・場面選択"],
    ),
    (
        "UD",
        "Up / Down",
        [
            "调整语速、移动光标",
            "Speed or selection",
            "速度・項目の選択",
        ],
    ),
    (
        "L R",
        "Q / E",
        ["换段、翻页", "Passage or page", "場面・ページ送り"],
    ),
    (
        "SELECT",
        "O",
        ["回到上一次分岔", "Last choice", "前の分岐に戻る"],
    ),
];
