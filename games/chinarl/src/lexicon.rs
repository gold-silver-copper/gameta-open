//! Every word the game can say: one meaning, its Chinese, how that is read,
//! and its English. The map draws the Chinese; sentences ([`crate::say`])
//! are made from both.

/// A thing with a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noun {
    pub zh: &'static str,
    pub pinyin: &'static str,
    pub en: &'static str,
}

/// A deed. `zh` is the verb with what completes it (咬伤, bite and wound),
/// `en` the bare verb: its forms are the `english` crate's work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verb {
    pub zh: &'static str,
    pub en: &'static str,
}

const fn n(zh: &'static str, pinyin: &'static str, en: &'static str) -> Noun {
    Noun { zh, pinyin, en }
}

const fn v(zh: &'static str, en: &'static str) -> Verb {
    Verb { zh, en }
}

/// What the ground is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ground {
    Grass,
    Sand,
    Shallow,
    Water,
    Road,
    Soil,
    Paddy,
    Floor,
    Rock,
    Mountain,
    Snow,
    Bridge,
    Moss,
    Wall,
    Roof,
}

impl Ground {
    pub const ALL: [Ground; 15] = [
        Ground::Grass,
        Ground::Sand,
        Ground::Shallow,
        Ground::Water,
        Ground::Road,
        Ground::Soil,
        Ground::Paddy,
        Ground::Floor,
        Ground::Rock,
        Ground::Mountain,
        Ground::Snow,
        Ground::Bridge,
        Ground::Moss,
        Ground::Wall,
        Ground::Roof,
    ];

    pub const fn noun(self) -> Noun {
        match self {
            Ground::Grass => n("草", "cǎo", "grass"),
            Ground::Sand => n("沙", "shā", "sand"),
            Ground::Shallow => n("浅", "qiǎn", "shallows"),
            Ground::Water => n("水", "shuǐ", "water"),
            Ground::Road => n("路", "lù", "road"),
            Ground::Soil => n("土", "tǔ", "soil"),
            Ground::Paddy => n("田", "tián", "paddy field"),
            Ground::Floor => n("地", "dì", "floor"),
            Ground::Rock => n("石", "shí", "stone"),
            Ground::Mountain => n("山", "shān", "mountain"),
            Ground::Snow => n("雪", "xuě", "snow"),
            Ground::Bridge => n("桥", "qiáo", "bridge"),
            Ground::Moss => n("苔", "tái", "moss"),
            Ground::Wall => n("墙", "qiáng", "wall"),
            Ground::Roof => n("瓦", "wǎ", "roof tile"),
        }
    }

    /// The characters it is drawn with, the commonest first: near words
    /// for one thing, so that a river is not one character repeated.
    pub const fn drawn(self) -> &'static [char] {
        match self {
            Ground::Grass => &['草'],
            Ground::Sand => &['沙', '沙', '砂'],
            Ground::Shallow => &['浅', '水'],
            Ground::Water => &['水', '水', '河', '波'],
            Ground::Road => &['路', '路', '道'],
            Ground::Soil => &['土'],
            Ground::Paddy => &['田'],
            Ground::Floor => &['地'],
            Ground::Rock => &['石'],
            Ground::Mountain => &['山', '山', '岭', '峰'],
            Ground::Snow => &['雪', '雪', '冰'],
            Ground::Bridge => &['桥'],
            Ground::Moss => &['苔', '草'],
            Ground::Wall => &['墙'],
            Ground::Roof => &['瓦'],
        }
    }

    pub const fn blocks(self) -> bool {
        matches!(
            self,
            Ground::Water | Ground::Mountain | Ground::Snow | Ground::Wall
        )
    }

    /// Where drawing one kind of ground beside another shows no edge.
    pub const fn family(self) -> u8 {
        match self {
            Ground::Shallow | Ground::Water => 1,
            Ground::Mountain | Ground::Snow => 2,
            Ground::Wall => 3,
            Ground::Roof => 4,
            Ground::Floor => 5,
            Ground::Bridge => 6,
            Ground::Road => 7,
            Ground::Sand => 8,
            Ground::Paddy => 9,
            Ground::Grass | Ground::Soil | Ground::Rock | Ground::Moss => 0,
        }
    }
}

/// What stands on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Thing {
    Pine,
    Bamboo,
    Willow,
    Peach,
    Flower,
    Boulder,
    Lantern,
    Fire,
    Door,
    Table,
    Bed,
    Wine,
    Rice,
    Well,
    Mushroom,
    Buddha,
    Reed,
    Lotus,
    Incense,
}

impl Thing {
    pub const ALL: [Thing; 19] = [
        Thing::Pine,
        Thing::Bamboo,
        Thing::Willow,
        Thing::Peach,
        Thing::Flower,
        Thing::Boulder,
        Thing::Lantern,
        Thing::Fire,
        Thing::Door,
        Thing::Table,
        Thing::Bed,
        Thing::Wine,
        Thing::Rice,
        Thing::Well,
        Thing::Mushroom,
        Thing::Buddha,
        Thing::Reed,
        Thing::Lotus,
        Thing::Incense,
    ];

    pub const fn noun(self) -> Noun {
        match self {
            Thing::Pine => n("松", "sōng", "pine"),
            Thing::Bamboo => n("竹", "zhú", "bamboo"),
            Thing::Willow => n("柳", "liǔ", "willow"),
            Thing::Peach => n("桃", "táo", "peach tree"),
            Thing::Flower => n("花", "huā", "flower"),
            Thing::Boulder => n("岩", "yán", "boulder"),
            Thing::Lantern => n("灯", "dēng", "lantern"),
            Thing::Fire => n("火", "huǒ", "fire"),
            Thing::Door => n("门", "mén", "door"),
            Thing::Table => n("桌", "zhuō", "table"),
            Thing::Bed => n("床", "chuáng", "bed"),
            Thing::Wine => n("酒", "jiǔ", "wine"),
            Thing::Rice => n("稻", "dào", "rice"),
            Thing::Well => n("井", "jǐng", "well"),
            Thing::Mushroom => n("菇", "gū", "mushroom"),
            Thing::Buddha => n("佛", "fó", "Buddha"),
            Thing::Reed => n("苇", "wěi", "reed"),
            Thing::Lotus => n("莲", "lián", "lotus"),
            Thing::Incense => n("香", "xiāng", "incense"),
        }
    }

    pub const fn blocks(self) -> bool {
        matches!(
            self,
            Thing::Pine
                | Thing::Bamboo
                | Thing::Willow
                | Thing::Peach
                | Thing::Boulder
                | Thing::Lantern
                | Thing::Fire
                | Thing::Table
                | Thing::Bed
                | Thing::Well
                | Thing::Buddha
        )
    }

    /// How far its light reaches, in tiles, if it gives any.
    pub const fn shines(self) -> Option<f32> {
        match self {
            Thing::Lantern => Some(6.5),
            Thing::Fire => Some(8.0),
            Thing::Incense => Some(2.5),
            _ => None,
        }
    }
}

/// Who walks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Who {
    Me,
    Tiger,
    Merchant,
    Child,
    Dog,
    Hen,
    Fish,
    Monk,
    Crane,
    Ghost,
    Ox,
    Dragon,
}

impl Who {
    pub const ALL: [Who; 12] = [
        Who::Me,
        Who::Tiger,
        Who::Merchant,
        Who::Child,
        Who::Dog,
        Who::Hen,
        Who::Fish,
        Who::Monk,
        Who::Crane,
        Who::Ghost,
        Who::Ox,
        Who::Dragon,
    ];

    /// The character it is on the map; `noun` is what it is called.
    pub const fn glyph(self) -> char {
        match self {
            Who::Me => '我',
            Who::Tiger => '虎',
            Who::Merchant => '商',
            Who::Child => '童',
            Who::Dog => '狗',
            Who::Hen => '鸡',
            Who::Fish => '鱼',
            Who::Monk => '僧',
            Who::Crane => '鹤',
            Who::Ghost => '鬼',
            Who::Ox => '牛',
            Who::Dragon => '龙',
        }
    }

    pub const fn noun(self) -> Noun {
        match self {
            Who::Me => n("你", "nǐ", "you"),
            Who::Tiger => n("老虎", "lǎohǔ", "tiger"),
            Who::Merchant => n("商人", "shāngrén", "merchant"),
            Who::Child => n("孩童", "háitóng", "child"),
            Who::Dog => n("狗", "gǒu", "dog"),
            Who::Hen => n("母鸡", "mǔjī", "hen"),
            Who::Fish => n("鱼", "yú", "fish"),
            Who::Monk => n("僧人", "sēngrén", "monk"),
            Who::Crane => n("白鹤", "báihè", "white crane"),
            Who::Ghost => n("女鬼", "nǚguǐ", "ghost"),
            Who::Ox => n("水牛", "shuǐniú", "water buffalo"),
            Who::Dragon => n("龙", "lóng", "dragon"),
        }
    }

    pub const fn hostile(self) -> bool {
        matches!(self, Who::Tiger | Who::Ghost)
    }
}

pub const IRON_SWORD: Noun = n("铁剑", "tiějiàn", "iron sword");
pub const BAMBOO_HAT: Noun = n("竹笠", "zhúlì", "bamboo hat");
pub const RICE_WINE: Noun = n("米酒", "mǐjiǔ", "rice wine");

pub const BITE: Verb = v("咬伤", "bite");
pub const CLAW: Verb = v("抓破", "claw");
pub const SLASH: Verb = v("砍中", "slash");
pub const STAB: Verb = v("刺穿", "stab");

/// Where a blow lands.
pub const PARTS: [Noun; 4] = [
    n("左臂", "zuǒbì", "left arm"),
    n("肩膀", "jiānbǎng", "shoulder"),
    n("后背", "hòubèi", "back"),
    n("右腿", "yòutuǐ", "right leg"),
];

/// A number up to ninety-nine as it is said: 十二 for 12.
pub fn number(value: u32) -> String {
    const DIGITS: [&str; 10] = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    let digit = |d: u32| DIGITS.get(d as usize).copied().unwrap_or("");
    let (tens, ones) = (value.min(99) / 10, value.min(99) % 10);
    let mut out = String::new();
    if tens > 1 {
        out.push_str(digit(tens));
    }
    if tens > 0 {
        out.push('十');
    }
    if ones > 0 || tens == 0 {
        out.push_str(digit(ones));
    }
    out
}
