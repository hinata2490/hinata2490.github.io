//! Conversation: authored scenes cast by the simulation.
//!
//! A scene is data (`SCENES`): conditions on the situation and on the one
//! speaking, beats of lines, and choices. Lines are written in several voices
//! (a child, the young, the grown, the old; the bold, the timid, those who
//! hold to the old ways) and the first that fits the speaker is used. Slots in
//! braces are filled from the state of the world (`fill`); a scene never says
//! what the kernel does not hold. Choices may be gated, and their outcomes
//! are real: memories of the traveller, promises, confessions, suspicion,
//! credit taken or refused — logged as events that travel as gossip.
//!
//! People with no scene to play make small talk, assembled from state.
//!
//! ## Writing a scene
//! 1. Add a `SceneDef` to `SCENES` (order is priority: earlier scenes win).
//! 2. `when`: conditions the speaker and situation must meet (`Cond`).
//! 3. `beats`: the first is where the scene opens. Each beat has `lines`
//!    (the first whose voice and conditions fit is said) and `choices`.
//! 4. Each choice: `key` (what the client sends to `say`), `text` (what the
//!    traveller says), `gate` (conditions to offer it), `acts` (what it
//!    changes), `reply` (lines said after it), `next` (a beat id, or "" to end).
//! 5. Slots: {name} {you} {trade} {place} {kind} {trouble} {detail} {sick}
//!    {deed} {deed_done} {told} {years} {you_then} {feast} {dead} {saying}
//!    {season_line} {work_line} {gossip} {blame} {answer} {since_line}
//!    {aftertale} (what a deed left that one can still point at) {i} (how
//!    the speaker says "I", by sex and age).
//!    A slot the state cannot fill makes the line unusable (the next voice is tried).

use crate::events::*;
use crate::ids::*;
use crate::mage::{self, PLAYER, SHRINE};
use crate::magic;
use crate::model::*;
use crate::narrate::{self as n, RefStyle};
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Trouble,
    NoTrouble,
    Stranger,
    Met,
    Named,
    IsChild,
    IsYoung,
    IsAdult,
    IsElder,
    Traditional,
    Keeper,
    HouseHurt,
    HasSick,
    SawAtNight,
    DeedHereRecent,
    CreditedToThem,
    Grateful,
    KnowsYou,
    Fond,
    VeryFond,
    StayedAWhile,
    Recognized,
    FamilyStory,
    WrongLegend,
    Bereaved,
    Survivor,
    Idle,
    KnowsAnswer,
    Feast,
    Fearful,
    HasKeeper,
    /// The traveller promised to try and did nothing (`Suspected.a` = 2 on that promise), within the year.
    LetDown,
    /// The deed the scene is about did harm / did not.
    Harmful,
    Kindly,
    /// The traveller came here less than a year ago (this stay).
    Newcomer,
    /// The traveller has lived here a year or more (this stay): a neighbour now.
    Settled,
    /// The place's healer worked over the sick one in this illness, and they are still ill.
    HealerTried,
    /// The traveller has not stayed here before (and no one has recognised them here today).
    FirstVisit,
    /// The speaker saw the deed done / worked out who did it without seeing.
    SawIt,
    Inferred,
    /// A practitioner who read the traveller's working for what it was (`Noticed`), lately.
    Peer,
    /// The traveller's own kin or old friend among the elves (`Player::kin`).
    Kin,
    /// A shrine keeper who prayed lately; and whether it was answered.
    KeeperPrayed,
    PrayerAnswered,
    PrayerUnanswered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Any,
    Child,
    Young,
    Adult,
    Elder,
    Bold,
    Timid,
    Trad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The traveller gives the name of this persona.
    Name,
    Regard(i8),
    Awe(i8),
    Fear(i8),
    /// A promise to come back (logged).
    Promise,
    /// A promise to try tonight (logged, `Promised.a` = 1); unkept, it is remembered.
    Vow,
    /// The traveller lets them glimpse the truth (logged).
    Confide,
    /// They come to suspect the traveller: 0 of witchcraft, 1 of lying, 2 of standing by (logged).
    Suspect(u8),
    /// The shrine keeper takes (1) or refuses (0) the credit (logged).
    Credit(u8),
    /// The traveller thinks of a working for the trouble (offered to the client).
    Offer,
    /// The keeper shows their rite (offered to the client for `analyse`).
    Watch,
    /// The house gives what little it can.
    Gift,
    /// The traveller offers to treat the sick one (a healing working, offered to the client).
    OfferHeal,
}

pub struct Line {
    pub v: Voice,
    pub when: &'static [Cond],
    pub t: &'static str,
}

pub struct Choice {
    pub key: &'static str,
    pub text: &'static str,
    pub gate: &'static [Cond],
    pub acts: &'static [Act],
    pub reply: &'static [Line],
    pub next: &'static str,
}

pub struct Beat {
    pub id: &'static str,
    pub lines: &'static [Line],
    pub choices: &'static [Choice],
}

pub struct SceneDef {
    pub id: &'static str,
    pub when: &'static [Cond],
    pub beats: &'static [Beat],
}

const fn l(v: Voice, t: &'static str) -> Line {
    Line { v, when: &[], t }
}
const fn lw(v: Voice, when: &'static [Cond], t: &'static str) -> Line {
    Line { v, when, t }
}

use Act::*;
use Cond::*;
use Voice::*;

pub const SCENES: &[SceneDef] = &[
    // ---- a survivor, after the traveller's calamity
    SceneDef {
        id: "aftermath",
        when: &[IsAdult, Bereaved],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Elder, "{name}は、まだ土の新しい墓の前に、膝を折って座っていた。{dead}の名が刻まれている。「わしより先に逝くとはな。{told}」"),
                l(Timid, "{name}は、墓の前から立てずにいた。{dead}の名を、指で何度もなぞっている。「{told}……{i}には、まだ分からないんです」"),
                l(Any, "{name}は、{dead}の墓に水をかけていた。「{told}」そう言って、しばらく黙った。"),
            ],
            choices: &[
                Choice { key: "comfort", text: "……気の毒に", gate: &[], acts: &[Regard(4)], reply: &[l(Any, "{name}は小さくうなずいた。「よそから来たあんたに、そう言ってもらえるとはね」")], next: "" },
                Choice { key: "ask_who", text: "誰の仕業だと？", gate: &[], acts: &[], reply: &[l(Any, "「{blame}」")], next: "" },
                Choice {
                    key: "confess",
                    text: "私がやった",
                    gate: &[],
                    acts: &[Fear(45), Regard(-70), Suspect(0)],
                    reply: &[l(Bold, "{name}はゆっくり立ち上がった。あなたの顔をしばらく見つめ、それから何も言わずに背を向けた。肩が震えていた。"), l(Any, "{name}は、聞き違いかというようにあなたを見た。それから顔色が変わり、声も出さずに後ずさった。")],
                    next: "",
                },
            ],
        }],
    },
    // ---- the traveller's own people, in the old forest
    SceneDef {
        id: "kin",
        when: &[Kin],
        beats: &[Beat {
            id: "open",
            lines: &[l(Any, "{kin_open}")],
            choices: &[
                Choice { key: "home", text: "ただいま", gate: &[], acts: &[Regard(6)], reply: &[l(Any, "{kin_home}")], next: "news" },
                Choice { key: "ask", text: "みんなは、変わりないか", gate: &[], acts: &[Regard(3)], reply: &[], next: "news" },
                Choice { key: "passing", text: "通りがかっただけだ。また出る", gate: &[], acts: &[Regard(-4)], reply: &[l(Any, "「そう。いつもそうね」{name}は、それ以上何も言わなかった。"), l(Elder, "「そうか」{name}は、それだけ言った。"), l(Child, "「もう行っちゃうの」{name}は、口をとがらせた。")], next: "" },
            ],
        }, Beat {
            id: "news",
            lines: &[l(Any, "「{kin_news}」")],
            choices: &[Choice { key: "leave", text: "（うなずく）", gate: &[], acts: &[], reply: &[], next: "" }],
        }],
    },
    // ---- a practitioner who read the traveller's working for what it was
    SceneDef {
        id: "peer",
        when: &[Peer],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Elder, "{name}は、あなたが一人になるのを待っていたようだった。「{peer_deed}。……わしも四十年この仕事をしてきたが、あれだけのことをすれば、ふつうは土地がひと月は痩せる。なのに、土地はほとんど減っとらん。あんた、どこから汲んだ」"),
                l(Bold, "{name}は、あなたの前に立った。「{peer_deed}。あれ、あんただろう。……汲んだ跡がない。{i}にだって、それくらいは分かる」"),
                l(Child, "{name}が、あなたの袖を引いた。「ねえ。{peer_deed}でしょ。あのとき、地面の下がちっとも動かなかった。ほかの人がやると、ぐうって引っぱられるのに」"),
                l(Young, "{name}は、あなたのそばに来て、声を落とした。「{peer_deed}。……あれ、あんただろう。{i}、少しだけ分かるんだ。土地から汲んだ跡が、ほとんどなかった」"),
                l(Any, "{name}は、あなたの手もとをじっと見ていた。「{peer_deed}。……あんたの術は、汲み方が妙に少ない。{i}も、少しは心得があるんでね」"),
            ],
            choices: &[
                Choice { key: "rich", text: "この土地が豊かなんだろう", gate: &[], acts: &[Regard(-2)], reply: &[l(Any, "「……そういうことにしておくよ」{name}は、納得していない顔をした。")], next: "" },
                Choice { key: "vessel", text: "器が大きいだけだ", gate: &[], acts: &[Confide, Awe(30), Fear(10)], reply: &[l(Any, "{name}は息をのんだ。「器が……。それだけで、あれを？ ……宮廷の魔法使いでも、ひと月寝こむぞ」")], next: "" },
                Choice { key: "told", text: "このことを、誰かに話したか", gate: &[], acts: &[], reply: &[l(Any, "「{told_to}」")], next: "" },
            ],
        }],
    },
    // ---- an old acquaintance knows the unchanged face
    SceneDef {
        id: "return_known",
        when: &[Recognized],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Adult, &[], "{name}は、あなたの顔から目を離さなかった。「……あんた、{years}年前に来た{you_then}だろう。{i}が子どもの頃だ。どうして、ちっとも年を取ってないんだ」"),
                l(Elder, "{name}は杖を止め、目をすがめた。「{you_then}……{years}年前の。あのときと、皺ひとつ変わっとらん。わしのほうは、こんなになったというのに」"),
                l(Any, "{name}は、あなたを見て足を止めた。「{years}年前に来た{you_then}だね。間違いない」"),
            ],
            choices: &[
                Choice { key: "admit", text: "覚えていてくれたのか", gate: &[], acts: &[Confide, Awe(20)], reply: &[l(Any, "{name}は笑おうとして、うまく笑えなかった。「覚えてるさ。……そうか。あんたは、そういう人なんだね」")], next: "since" },
                Choice { key: "deny", text: "人違いだろう。それはきっと、私の親だ", gate: &[], acts: &[Regard(-4)], reply: &[l(Trad, "「……そうかい。親子ってのは、似すぎることもあるもんだ」{name}は納得していない顔で言った。"), l(Any, "「親子ってのは、そんなに似るものかね」{name}は首をかしげた。")], next: "" },
                Choice { key: "ask_since", text: "あれから、ここはどうなった", gate: &[], acts: &[Regard(3)], reply: &[], next: "since" },
            ],
        }, Beat {
            id: "since",
            lines: &[l(Any, "「{since_line}」")],
            choices: &[Choice { key: "leave", text: "（うなずく）", gate: &[], acts: &[], reply: &[], next: "" }],
        }],
    },
    // ---- a child saw the traveller at work in the night
    SceneDef {
        id: "night_child",
        when: &[IsChild, SawAtNight],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Bold, "{name}が、あなたの袖をぐいと引いた。「ねえ。あの晩、外で手をこうやってたの、あんたでしょ。窓から見てたんだから」"),
                l(Timid, "{name}が、物陰からあなたを見ていた。目が合うと、小さな声で言った。「……あの晩、見ちゃった。光ってた」"),
                l(Any, "{name}が寄ってきて、あなたを見上げた。「夜中に起きてたの、{i}だけだったんだよ。あんた、何してたの」"),
            ],
            choices: &[
                Choice { key: "hush", text: "内緒にしてくれるかい", gate: &[], acts: &[Confide, Regard(12)], reply: &[l(Any, "{name}は真面目な顔でうなずいた。「うん。誰にも言わない。……でも、また見せてね」")], next: "" },
                Choice { key: "deny", text: "夢でも見たんだろう", gate: &[], acts: &[Regard(-6)], reply: &[l(Bold, "「夢じゃないもん」{name}は口をとがらせて、走っていってしまった。"), l(Any, "{name}は何か言いかけて、黙った。")], next: "" },
                Choice { key: "show", text: "見ててごらん", gate: &[], acts: &[Awe(35), Confide], reply: &[l(Any, "あなたが指を鳴らすと、{name}の手のひらに小さな火が灯り、消えた。{name}は目をまんまるにして、手のひらとあなたの顔を、何度も見比べた。")], next: "" },
            ],
        }],
    },
    // ---- the shrine keeper and the credit
    SceneDef {
        id: "keeper_credit",
        when: &[Keeper, DeedHereRecent, CreditedToThem],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Bold, "{name}は祠の石段を掃いていたが、あなたを見ると箒を止めた。「聞いたろう。{deed}。わしの祈りが届いたのだと、皆が礼に来る」誇らしげに言ってから、{name}はあなたの目をちらりと見た。"),
                l(Trad, "{name}は祠の前で手を合わせていた。「{deed}。神さまはちゃんと見ておられる。……そうだろう、旅の人」"),
                l(Any, "{name}は祠の掃除の手を止めた。「{deed}。皆はわしの祈りのおかげだと言う。……わしには、どうもそうは思えんのだが」"),
            ],
            choices: &[
                Choice { key: "let_be", text: "祈りが届いたのでしょう", gate: &[], acts: &[Credit(1), Regard(10)], reply: &[l(Any, "{name}は、ほっとしたように息を吐いた。「そう、そうだな。……ありがとうよ」")], next: "" },
                Choice { key: "hint", text: "祈りだけで届いたのかどうか", gate: &[], acts: &[Credit(0), Awe(15), Fear(10)], reply: &[l(Trad, "{name}の顔がこわばった。「……妙なことを言うな。わしは何も聞かなかった」"), l(Any, "{name}は長いあいだ黙っていた。「やはり、あんたか。……皆には、わしからは何も言わん。手柄を盗むつもりもない」")], next: "" },
                Choice { key: "watch", text: "祠の所作を、見せてもらえないか", gate: &[], acts: &[Watch, Regard(4)], reply: &[l(Any, "「見ても、ありがたいものではないよ。形ばかりのものだ」そう言いながらも、{name}は鈴を手に取った。")], next: "" },
            ],
        }],
    },
    // ---- the house it was done for, a week or so after
    SceneDef {
        id: "grateful",
        when: &[Grateful],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Any, &[SawIt], "{name}が戸口に立って、あなたを待っていた。「{deed}。……あの晩、{i}は見てたんだよ。礼を言わせておくれ」"),
                lw(Elder, &[SawIt], "{name}は、あなたの手を両手で包んだ。「{deed}。この目で見た。……長生きはするもんだね」"),
                lw(Any, &[Inferred], "{name}が戸口に立って、あなたを待っていた。「{deed}。あんたが来た日からだ。……あんたなんだろう？ 違うなら、それでもいい」"),
                lw(Timid, &[Inferred], "{name}は、あなたの前で何度か口を開きかけた。「{deed}。……あの、間違ってたらごめんなさい。旅の人が、何かしてくれたんじゃないかって」"),
                lw(Child, &[], "{name}が駆けてきた。「ねえ、聞いた？ {deed}。祠の神さまのおかげなんだって」"),
                l(Any, "{name}は、あなたを見ると顔をほころばせた。「不思議なこともあるもんだね。{deed}。祠にお礼を上げてきたところさ」"),
                l(Any, "{name}は、洗い物の手を止めて言った。「聞いておくれよ、旅の人。{deed}。うちじゃ、まだ皆で首をかしげてるんだ」"),
                l(Elder, "{name}は日だまりで、あなたを手招きした。「{deed}。わしの歳になっても、こんなことは初めてだ」"),
            ],
            choices: &[
                Choice { key: "glad", text: "それはよかった", gate: &[], acts: &[Regard(5)], reply: &[l(Any, "「よかったよ。本当に」{name}は、何度もうなずいた。")], next: "" },
                Choice { key: "deflect", text: "私は何もしていない", gate: &[KnowsYou], acts: &[Regard(6), Awe(5)], reply: &[l(Any, "{name}は笑った。「そういうことにしておくよ。でも、うちの子らには話して聞かせるからね」")], next: "" },
                Choice { key: "gift", text: "（差し出された干し肉を受け取る）", gate: &[KnowsYou], acts: &[Gift, Regard(8)], reply: &[l(Any, "{name}はうれしそうに包みを押しつけた。蓄えの少ない家の、精一杯だった。")], next: "" },
            ],
        }],
    },
    // ---- a grandchild with the family story
    SceneDef {
        id: "family_story",
        when: &[FamilyStory],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Child, "{name}は、あなたの荷をしげしげと見た。「{trade}さん？ うちのじいちゃんがね、むかし旅の{trade}が来て、{deed_done}って、いつも言うの」"),
                l(Any, "{name}は、あなたの荷を見て首をかしげた。「{trade}さんか。うちには言い伝えがあってね。{years}年前、旅の{trade}が来て、{deed_done}んだと。親父が子どもの頃の話さ」"),
            ],
            choices: &[
                Choice { key: "listen", text: "その人は、どんな人だった？", gate: &[], acts: &[Regard(3)], reply: &[l(Any, "「名前は{you_then}だったって。背が高かったとか低かったとか、話すたびに変わるんだけどね」{name}は笑った。")], next: "" },
                Choice { key: "reveal", text: "それは私だ", gate: &[], acts: &[Confide, Awe(25), Fear(8)], reply: &[l(Child, "{name}は、冗談だと思って笑いかけ、あなたの顔を見て、笑うのをやめた。"), l(Any, "「……からかわないでくれ」と{name}は言った。けれど、それきりあなたから目を離さなかった。")], next: "" },
                Choice { key: "nod", text: "いい話だ", gate: &[], acts: &[], reply: &[], next: "" },
            ],
        }],
    },
    // ---- a villager tells the old story, wrongly
    SceneDef {
        id: "wrong_legend",
        when: &[WrongLegend, Stranger],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Elder, &[Harmful], "{name}は、子どもらを炉端に寄せて、低い声で話していた。「――{told}。……忘れるんじゃないよ」そして、あなたに気づいて口をつぐんだ。「……旅の人か。この{kind}の昔の話さ」"),
                lw(Any, &[Harmful], "{name}は、炉の火を見ながら、低い声で言った。「この{kind}には、子どもらに必ず聞かせる話がある。{told}」"),
                lw(Any, &[Harmful, FirstVisit], "{name}は、あなたが{place}は初めてだと知ると、声を落とした。「この{kind}じゃ、よそから来た人には一度は話すことにしてるんだ。{told}」"),
                lw(Elder, &[Kindly], "{name}は、焚き火の向こうで若い者たちに話して聞かせていた。「――{told}」そして、あなたに気づいて手招きした。「旅の人も聞いていきな。この{kind}の昔話さ」"),
                lw(Any, &[Kindly], "{name}は、聞いてくれる人を見つけたという顔で寄ってきた。「この{kind}には、こんな話があるんだ。{told}」"),
                lw(Any, &[Kindly, FirstVisit], "{name}は、あなたが{place}は初めてだと知ると、得意げに言った。「この{kind}には、こんな話があるんだ。{told}」"),
            ],
            choices: &[
                Choice { key: "correct", text: "本当は、そうではなかった", gate: &[], acts: &[Suspect(1), Regard(-6)], reply: &[lw(Elder, &[Harmful], "「よそ者に何が分かる。あの日のことは、この{kind}の者なら誰でも親から聞かされてるんだ」{name}の声は震えていた。"), l(Elder, "「何を言う。わしの爺さまが、この目で見たと言っておったんだ」{name}はむっとして、火に薪をくべた。"), l(Any, "{name}は鼻で笑った。「見てきたようなことを言うね。よそ者が」")], next: "" },
                Choice { key: "more", text: "それから、どうなった", gate: &[], acts: &[Regard(5)], reply: &[lw(Any, &[Feast], "「それで毎年この日に、{feast}をやるのさ。今日がそうだよ」"), l(Any, "「{aftertale}」"), l(Any, "「それでおしまいさ。昔話なんてのは、そういうもんだ」")], next: "" },
                Choice { key: "nod", text: "いい話だ", gate: &[Kindly], acts: &[Regard(2)], reply: &[], next: "" },
                Choice { key: "grieve", text: "……むごい話だ", gate: &[Harmful], acts: &[Regard(4)], reply: &[l(Any, "「ああ。忘れちゃいけない話さ」{name}は火を見つめた。")], next: "" },
            ],
        }],
    },
    // ---- someone the traveller promised to help, and then did nothing
    SceneDef {
        id: "let_down",
        when: &[LetDown],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Timid, "{name}は、あなたに気づくと、何か言いかけて、やめた。それから小さな声で言った。「……あの晩、待ってたんです。何か起きるんじゃないかって」"),
                l(Any, "{name}は、あなたを見ると目をそらした。「今夜、やれるだけのことをしてみるって、言ったよね。……あれから、何も変わらなかった」"),
            ],
            choices: &[
                Choice { key: "sorry", text: "すまない。力が及ばなかった", gate: &[], acts: &[Regard(3)], reply: &[l(Any, "「……いいんだ。旅の人に、すがったほうが悪かった」{name}はそう言って、背を向けた。")], next: "" },
                Choice { key: "wait", text: "まだ、終わってはいない", gate: &[Trouble], acts: &[Regard(-2)], reply: &[l(Any, "「口だけなら、誰でも言えるよ」{name}は、それでもあなたの顔をもう一度だけ見た。")], next: "" },
                Choice { key: "leave", text: "（黙って頭を下げる）", gate: &[], acts: &[], reply: &[], next: "" },
            ],
        }],
    },
    // ---- someone who saw the traveller stand by
    SceneDef {
        id: "idle_reproach",
        when: &[Idle, Met, IsAdult],
        beats: &[Beat {
            id: "open",
            lines: &[l(Any, "{name}は、あなたを見ると顔をしかめた。「あんた、あのときもここにいたね。何でも知ってるような顔をしてさ。……あの年、{blame}」")],
            choices: &[
                Choice { key: "sorry", text: "……すまなかった", gate: &[], acts: &[Regard(2)], reply: &[l(Any, "「謝られても、死んだ者は戻らないよ」{name}はそれだけ言って、行ってしまった。")], next: "" },
                Choice { key: "nothing", text: "私には何もできなかった", gate: &[], acts: &[Suspect(2), Regard(-5)], reply: &[l(Any, "「そうかい」{name}は、あなたの杖と荷を、値踏みするように見た。")], next: "" },
            ],
        }],
    },
    // ---- the plea
    SceneDef {
        id: "plea",
        when: &[Trouble, HouseHurt, IsAdult],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Any, &[HasSick, HealerTried, Newcomer], "{name}が、あなたを呼び止めた。「旅の{trade}さん。うちの{sick}を見てもらえないかね。{healer}が来てくれたんだが、{healer_said}。……{trouble}のさなかに、これだ」"),
                lw(Elder, &[HasSick, HealerTried, Newcomer], "{name}は戸口に立ったまま、奥を振り返った。「うちの{sick}が、もう{ill_days}日も起きられん。{healer}も手を尽くしてくれたが、{healer_said}。……{trade}さん、あんたの薬で、何とかならんかね」"),
                lw(Elder, &[HasSick, Newcomer], "{name}は戸口の柱にすがって、あなたの荷を見た。「{trade}さんかね。……{trouble}で畑はこのざまだし、うちの{sick}は熱が下がらん。悪いことは重なるもんだ」"),
                lw(Timid, &[HasSick, Newcomer], "{name}は、あなたの荷の薬草に目をとめて、おずおずと寄ってきた。「あの……{trade}さん、ですよね。うちの{sick}が、{ill_days}日も熱が引かなくて。{trouble}で、町の薬も手に入らなくて」"),
                lw(Any, &[HasSick, Newcomer], "{name}が、通りかかったあなたを呼び止めた。「旅の{trade}さんだろう。悪いときに来たね。{trouble}で畑はこのありさまだし、うちの{sick}は、もう幾日も起き上がれない。……よその土地の知恵で、何かないかね」"),
                lw(Trad, &[Newcomer], "{name}は空を見上げてから、あなたを見た。「よそから来た人なら知らんだろうが、{trouble}でな。この{kind}は、もう神頼みしかない」"),
                lw(Timid, &[Newcomer], "{name}は、話しかけていいものか迷うように、何度かあなたの前を行き来した。「あの……{trade}さん。{trouble}のこと、何か、よその土地の知恵はありませんか」"),
                lw(Any, &[Newcomer], "{name}があなたの荷を見て、話しかけてきた。「{trade}さんか。悪いときに来たね。{trouble}で、この{kind}はどこも参ってるんだ」"),
                lw(Any, &[Newcomer], "{name}は、井戸の順番を待ちながら、あなたに話しかけてきた。「旅の人かい。見てのとおりさ。{trouble}で、どこの家も顔色が悪い」"),
                lw(Any, &[Newcomer], "{name}は、あなたを見るなり首を振った。「{trade}さん、よりによってこんなときに。{trouble}で、この{kind}はいま、人をもてなす余裕もないんだよ」"),
                lw(Any, &[HasSick, HealerTried, Settled], "{name}が、あなたの住まいの戸を叩いた。「{you}、すまないが来てくれないか。うちの{sick}が{ill_days}日も起きられない。{healer}も来てくれたけど、{healer_said}。……{trouble}のさなかに、これだ」"),
                lw(Any, &[HasSick, Settled], "{name}が、朝早くにあなたの住まいへ来た。「{you}。うちの{sick}が、{ill_days}日も熱が引かないんだ。{trouble}で、町の薬も来ない。……診てやってくれないか」"),
                lw(Elder, &[Settled], "{name}は、あなたの住まいの前で足を止めた。「{you}も、{trouble}には参ってるだろう。……あんたはもう、この{kind}の者だからな。ちょっと聞いてくれるか」"),
                lw(Any, &[Settled], "{name}は、あなたの住まいの垣根ごしに声をかけてきた。「{you}のところは、どうだい。{trouble}で、うちはもう限界だよ」"),
                lw(Timid, &[Settled], "{name}は、あなたの住まいの前を何度か行き来してから、ようやく戸口に立った。「あの……{you}。{trouble}のこと、何か、知恵はありませんか」"),
            ],
            choices: &[
                Choice { key: "ask", text: "何があったのか、聞かせてくれ", gate: &[], acts: &[Regard(3)], reply: &[], next: "tell" },
                Choice { key: "name", text: "{you_name}という。草を少し扱っている", gate: &[Newcomer], acts: &[Name, Regard(5)], reply: &[], next: "tell" },
                Choice { key: "treat", text: "{sick}を診せてくれないか", gate: &[HasSick], acts: &[OfferHeal, Regard(6)], reply: &[l(Any, "{name}は、はっとしてあなたを奥へ通した。寝床の{sick}は、浅い息をしていた。")], next: "" },
                Choice { key: "promise_help", text: "今夜、やれるだけのことをしてみよう", gate: &[KnowsAnswer], acts: &[Offer, Vow, Regard(8)], reply: &[l(Trad, "{name}は眉をひそめた。「まじないなら、祠の人に頼むよ。……でもまあ、薬草なら、ありがたくもらっておこう」"), l(Any, "{name}は、すがるような目であなたを見た。「本当かい。何でもいい、頼むよ」")], next: "" },
                Choice { key: "decline", text: "すまないが、私にはどうにもできない", gate: &[], acts: &[Regard(-8)], reply: &[lw(Any, &[Settled], "「……そうか。あんたにも、できないことはあるよな」{name}は目を伏せた。"), l(Any, "「……そうだよな。旅の人に頼むことじゃなかった」{name}は目を伏せた。")], next: "" },
            ],
        }, Beat {
            id: "tell",
            lines: &[l(Any, "「{detail}」{name}はそう言って、深いため息をついた。"), l(Any, "「{detail}」{name}は、言いながら自分の手を見ていた。"), l(Any, "{name}は少し黙ってから、話しはじめた。「{detail}」")],
            choices: &[
                Choice { key: "promise_help", text: "今夜、やれるだけのことをしてみよう", gate: &[KnowsAnswer], acts: &[Offer, Vow, Regard(8)], reply: &[l(Any, "{name}は、半ば信じていない顔で、それでも頭を下げた。"), l(Any, "{name}は、しばらくあなたの顔を見ていた。「……あてにしないで待ってるよ」"), lw(Any, &[Settled], "「あんたがそう言うなら」{name}は、少しだけ肩の力を抜いた。"), l(Elder, "「年寄りに、気休めはいらんよ」そう言いながら、{name}は小さく頭を下げた。")], next: "" },
                Choice { key: "treat", text: "{sick}を診せてくれないか", gate: &[HasSick], acts: &[OfferHeal, Regard(6)], reply: &[l(Any, "{name}は黙ってうなずき、あなたを奥へ通した。")], next: "" },
                Choice { key: "ask_shrine", text: "祠では、何と言っている？", gate: &[HasKeeper], acts: &[], reply: &[l(Any, "「祠の{keeper}が、毎晩お祈りしてくれてる。……効いてるのかどうかは、分からないけどね」")], next: "" },
                Choice { key: "leave", text: "……気の毒に", gate: &[], acts: &[Regard(-2)], reply: &[], next: "" },
            ],
        }],
    },
    // ---- a house with someone gravely ill, past what the place's healer could do
    SceneDef {
        id: "sick_house",
        when: &[IsAdult, HasSick, HealerTried],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Elder, &[Newcomer], "{name}は戸口に立ったまま、奥を振り返った。「うちの{sick}が、もう{ill_days}日も起きられん。{healer}も手を尽くしてくれたが、{healer_said}。……あんた、薬を扱うんだろう」"),
                lw(Timid, &[Newcomer], "{name}は、あなたの荷の薬草に目をとめて、おずおずと寄ってきた。「あの……うちの{sick}が、{ill_days}日も寝たきりで。{healer}さんは、{healer_said}」"),
                lw(Any, &[Newcomer], "{name}が、あなたの荷を見て呼び止めた。「旅の{trade}さんかい。……うちの{sick}を見てもらえないかね。{healer}が来てくれたんだが、{healer_said}」"),
                lw(Any, &[Newcomer], "{name}は井戸端で、あなたを呼び止めた。「{trade}さん、だよね。{sick}が寝ついて{ill_days}日になる。{healer}は、{healer_said}。……{i}は、どうしたらいい」"),
                lw(Any, &[Settled], "{name}が、あなたの住まいの戸を叩いた。「{you}、来てくれないか。うちの{sick}が{ill_days}日も起きられない。{healer}も来てくれたけど、{healer_said}」"),
            ],
            choices: &[
                Choice { key: "treat", text: "{sick}を診せてくれないか", gate: &[], acts: &[OfferHeal, Regard(6)], reply: &[l(Any, "{name}は、はっとしてあなたを奥へ通した。寝床の{sick}は、浅い息をしていた。")], next: "" },
                Choice { key: "trust_healer", text: "{healer}に任せたほうがいい", gate: &[], acts: &[Regard(-3)], reply: &[l(Any, "「……そうだね。{healer}も、ほかに手はないって顔をしてたけど」{name}は目を伏せた。")], next: "" },
                Choice { key: "leave", text: "（黙って頭を下げる）", gate: &[], acts: &[Regard(-2)], reply: &[], next: "" },
            ],
        }],
    },
    // ---- the distrustful elder
    SceneDef {
        id: "elder_doubt",
        when: &[IsElder, Traditional],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Any, &[Trouble], "{name}は、あなたを頭のてっぺんから足の先まで眺めまわした。「よそ者が来ると、ろくなことが起きん。{trouble}もな、山の神さまのお叱りだ。妙なまじないの真似ごとなぞ、するんじゃないぞ」"),
                lw(Any, &[DeedHereRecent], "{name}は、あなたの前に立ちはだかった。「近ごろ、この{kind}で妙なことが起きた。{deed}。……あんたが来てからだ」"),
                l(Any, "{name}は、あなたを横目で見た。「旅の者か。長居はせんことだ。この{kind}には、この{kind}の神さまがおられる」"),
            ],
            choices: &[
                Choice { key: "respect", text: "肝に銘じます", gate: &[], acts: &[Regard(8)], reply: &[l(Any, "「ふん。分かっとるならいい」{name}は少しだけ表情をゆるめた。")], next: "" },
                Choice { key: "ask_old", text: "昔の人は、こういうときどうしたんです", gate: &[], acts: &[Regard(4)], reply: &[l(Any, "{name}は少し考えてから言った。「{saying}」")], next: "" },
                Choice { key: "argue", text: "神さまより、井戸の深さを心配したほうがいい", gate: &[], acts: &[Regard(-12), Fear(5)], reply: &[l(Any, "{name}の顔が赤くなった。「罰当たりめ。……覚えておくぞ」")], next: "" },
            ],
        }],
    },
    // ---- the farewell
    SceneDef {
        id: "farewell",
        when: &[Fond, StayedAWhile],
        beats: &[Beat {
            id: "open",
            lines: &[
                l(Child, "{name}が、あなたの荷のひもを引っぱった。「もう行っちゃうの？ ……また来る？」"),
                l(Elder, "{name}は、あなたが荷をまとめているのを見て、目を細めた。「行くのかね。わしが生きているうちに、また寄っておくれ」"),
                l(Any, "{name}は、あなたが荷をまとめているのに気づいた。「もう行くのかい。……また来るかい」"),
            ],
            choices: &[
                Choice { key: "promise", text: "また来る", gate: &[], acts: &[Promise, Regard(6)], reply: &[l(Child, "「約束だよ」{name}は小指を差し出した。"), l(Any, "「約束だよ」{name}は笑った。「待ってるからね」")], next: "" },
                Choice { key: "truth", text: "次に来るとき、あなたはもう私を覚えていないかもしれない", gate: &[VeryFond], acts: &[Confide], reply: &[l(Any, "{name}は首をかしげた。「忘れるもんかね」それから、あなたの顔を見て、何か言いかけてやめた。")], next: "" },
                Choice { key: "bye", text: "元気で", gate: &[], acts: &[], reply: &[l(Any, "{name}は手を振った。")], next: "" },
            ],
        }],
    },
    // ---- the shrine keeper, after praying
    SceneDef {
        id: "keeper_prayed",
        when: &[Keeper, KeeperPrayed],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Any, &[PrayerAnswered], "{name}は祠の前で、濡れた石段を見ていた。「{prayed_when}、{power}に{prayed_for}をお願いした。聞いてくださったよ。……聞いてくださる年と、そうでない年がある」"),
                lw(Any, &[PrayerUnanswered], "{name}は祠の前に座りこんでいた。「{prayed_when}から、{power}に{prayed_for}をお願いしてる。……今年は、お声が遠い」"),
            ],
            choices: &[
                Choice { key: "why", text: "聞いてくださる年と、そうでない年の違いは？", gate: &[], acts: &[Regard(3)], reply: &[l(Any, "「{keeper_theory}」")], next: "" },
                Choice { key: "leave", text: "（祠に一礼する）", gate: &[], acts: &[Regard(2)], reply: &[], next: "" },
            ],
        }],
    },
    // ---- an ordinary day
    SceneDef {
        id: "quiet",
        when: &[NoTrouble, IsAdult],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Any, &[Feast], "{name}は晴れ着を着ていた。「今日は{feast}だよ。旅の人も、あとで顔を出すといい」"),
                l(Elder, "{name}は日だまりに腰をおろしていた。あなたに気づくと、目を細めた。「{season_line}」"),
                l(Any, "{work_line}{name}は手を止めて、あなたに会釈した。「{season_line}」"),
            ],
            choices: &[
                Choice { key: "help", text: "手伝おうか", gate: &[], acts: &[Regard(6)], reply: &[l(Any, "{name}は一瞬きょとんとして、それから笑った。「旅の人に手伝わせたなんて言ったら、笑われるよ。……でも、助かる」")], next: "" },
                Choice { key: "ask_place", text: "この{kind}で、近ごろ変わったことは？", gate: &[], acts: &[Regard(2)], reply: &[l(Any, "「{gossip}」")], next: "" },
                Choice { key: "leave", text: "（会釈して通り過ぎる）", gate: &[], acts: &[], reply: &[], next: "" },
            ],
        }],
    },
];

// ----- casting the scene -----------------------------------------------------------------------------

/// Who and what a scene is about, cast from the state.
#[derive(Clone, Debug, Default)]
pub struct Cast {
    pub speaker: PersonId,
    pub deed: EventId,
    pub sick: PersonId,
    pub dead: PersonId,
    /// Another event the scene is about (a healer's working, a prayer, a peer's reading).
    pub ev: EventId,
}

fn player_deeds_here(w: &World, s: SettleId) -> Vec<EventId> {
    w.player.deeds.iter().copied().filter(|&d| w.log.events[d.ix()].place == s).collect()
}

/// What the speaker's house suffers of the trouble: someone ill in it.
fn sick_in_house(w: &World, p: PersonId) -> PersonId {
    w.h(w.p(p).household).members.iter().copied().filter(|&m| m != p && w.present(m) && matches!(w.p(m).health, Health::Ill { .. } | Health::Failing { .. } | Health::Bedridden { .. })).min_by_key(|&m| (w.p(m).born, m)).unwrap_or(PersonId::NONE)
}

fn age(w: &World, p: PersonId) -> i32 {
    w.p(p).age_on(w.day)
}

/// Whether a condition holds, and what it casts.
fn holds(w: &World, c: Cond, cast: &mut Cast) -> bool {
    let p = cast.speaker;
    let x = w.p(p);
    let day = w.day;
    let here = w.player.loc;
    let memo = mage::memo(w, p);
    let a = age(w, p);
    match c {
        Trouble => mage::trouble(w, here).is_some(),
        NoTrouble => mage::trouble(w, here).is_none(),
        Stranger => memo.is_none(),
        Met => memo.is_some(),
        Named => memo.map_or(false, |m| m.named),
        IsChild => (6..14).contains(&a),
        IsYoung => (14..30).contains(&a),
        IsAdult => a >= 16,
        IsElder => a >= 60,
        Traditional => x.traits.traditional >= 30,
        Keeper => x.occupation == Occupation::ShrineKeeper,
        HouseHurt => {
            let Some(t) = mage::trouble(w, here) else { return false };
            cast.sick = sick_in_house(w, p);
            cast.sick.is_some() || w.h(x.household).plots > 0 || matches!(t.kind, mage::TroubleKind::Famine | mage::TroubleKind::Shortage | mage::TroubleKind::Plague | mage::TroubleKind::Fire)
        }
        HasSick => {
            cast.sick = sick_in_house(w, p);
            cast.sick.is_some()
        }
        SawAtNight => {
            let Some(m) = memo else { return false };
            match m.saw.iter().rev().copied().find(|&d| {
                let e = &w.log.events[d.ix()];
                e.slot == 3 && day - e.day <= 30
            }) {
                Some(d) => {
                    cast.deed = d;
                    true
                }
                None => false,
            }
        }
        DeedHereRecent => match player_deeds_here(w, here).into_iter().rev().find(|&d| {
            let e = &w.log.events[d.ix()];
            day - e.day <= 30 && !mage::small(e) && narrate_phrase(w, d).is_some()
        }) {
            Some(d) => {
                if cast.deed.is_none() {
                    cast.deed = d;
                }
                true
            }
            None => false,
        },
        CreditedToThem => cast.deed.is_some() && mage::deed_told(w, here, cast.deed).map_or(false, |l| l.var.op == VarOp::WhoSwap && (l.var.who == SHRINE || l.var.who == p)),
        Grateful => match w.h(x.household).tales.iter().rev().copied().find(|&d| {
            let e = &w.log.events[d.ix()];
            (3..=30).contains(&(day - e.day)) && !mage::deed_info(e).harm
        }) {
            Some(d) => {
                cast.deed = d;
                true
            }
            None => false,
        },
        KnowsYou => cast.deed.is_some() && memo.map_or(false, |m| m.saw.contains(&cast.deed) || (m.named && day - m.last <= 40)),
        Fond => memo.map_or(false, |m| m.regard >= 20 && day - m.last <= 30),
        VeryFond => memo.map_or(false, |m| m.regard >= 45),
        Newcomer => day - w.player.arrived < DAYS_PER_YEAR,
        Settled => day - w.player.arrived >= DAYS_PER_YEAR,
        StayedAWhile => mage::current_stay(w).map_or(false, |s| day - s.from >= 2),
        Recognized => memo.map_or(false, |m| m.recognized > 0 && mage::current_stay(w).map_or(false, |s| m.recognized >= s.from)),
        FamilyStory => {
            match w.h(x.household).tales.iter().copied().find(|&d| {
                let e = &w.log.events[d.ix()];
                day - e.day >= 10 * DAYS_PER_YEAR && x.born + 10 * DAYS_PER_YEAR > e.day
            }) {
                Some(d) if memo.map_or(true, |m| m.last < w.log.events[d.ix()].day + 30) => {
                    cast.deed = d;
                    true
                }
                _ => false,
            }
        }
        WrongLegend => {
            let st = w.s(here);
            match st.lore.iter().find(|l| w.log.events[l.event.ix()].kind == EventKind::Deed && l.var.op != VarOp::None && day - w.log.events[l.event.ix()].day >= 10 * DAYS_PER_YEAR) {
                Some(l) => {
                    cast.deed = l.event;
                    true
                }
                None => false,
            }
        }
        Bereaved | Survivor => {
            let harms: Vec<EventId> = player_deeds_here(w, here).into_iter().filter(|&d| {
                let e = &w.log.events[d.ix()];
                mage::deed_info(e).harm && day - e.day <= 3 * DAYS_PER_YEAR
            }).collect();
            for d in harms.into_iter().rev() {
                let dead = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && (e.causes.contains(&d) || e.causes.iter().any(|&c| w.log.get(c).map_or(false, |f| f.causes.contains(&d))))).map(|e| e.actor).find(|&v| v != p && w.is_kin(p, v));
                if let Some(v) = dead {
                    cast.deed = d;
                    cast.dead = v;
                    return true;
                }
                if c == Survivor && mage::place_wide(&w.log.events[d.ix()]) {
                    cast.deed = d;
                    return true;
                }
            }
            false
        }
        Idle => match mage::idle_through(w, here) {
            Some((t, _)) => {
                let dead = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.day >= w.log.events[t.ix()].day && e.day <= w.log.events[t.ix()].day + DAYS_PER_YEAR).map(|e| e.actor).find(|&v| w.is_kin(p, v));
                if let Some(v) = dead {
                    cast.dead = v;
                    cast.deed = t;
                    true
                } else {
                    false
                }
            }
            None => false,
        },
        // the traveller has worked that quantity before (a written working, or one that held)
        KnowsAnswer => mage::trouble(w, here).and_then(|t| t.answer).map_or(false, |c| w.player.grimoire.iter().any(|s| s.comp.quantity == c.quantity) || w.player.notebook.iter().any(|o| o.kind == 0 && o.outcome == 0 && o.comp.quantity == c.quantity)),
        Feast => mage::feast_today(w, here).is_some(),
        Fearful => memo.map_or(false, |m| m.fear >= 30),
        HasKeeper => w.s(here).residents.iter().any(|&r| w.p(r).occupation == Occupation::ShrineKeeper && w.present(r)),
        LetDown => w.log.at(here).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| day - e.day <= DAYS_PER_YEAR).any(|e| e.kind == EventKind::Suspected && e.actor == p && e.a == 2 && w.log.get(EventId(e.b.max(0) as u32)).map_or(false, |x| x.kind == EventKind::Promised)),
        Harmful => w.log.get(cast.deed).map_or(false, |e| e.kind == EventKind::Deed && mage::deed_info(e).harm),
        Kindly => w.log.get(cast.deed).map_or(true, |e| e.kind != EventKind::Deed || !mage::deed_info(e).harm),
        HealerTried => {
            if cast.sick.is_none() {
                cast.sick = sick_in_house(w, p);
            }
            let sick = cast.sick;
            let Some(Health::Ill { onset, .. }) = (if sick.is_some() { Some(w.p(sick).health) } else { None }) else { return false };
            match w.p(sick).life.iter().rev().take(10).copied().find(|&e| w.log.events[e.ix()].kind == EventKind::Working && w.log.events[e.ix()].patient == sick && e > onset) {
                Some(e) => {
                    cast.ev = e;
                    true
                }
                None => false,
            }
        }
        FirstVisit => !w.player.stays.iter().rev().skip(1).any(|st| st.place == here) && !w.log.at(here).iter().rev().take_while(|&&e| w.log.events[e.ix()].day == day).any(|&e| w.log.events[e.ix()].kind == EventKind::Recognized),
        SawIt => cast.deed.is_some() && memo.map_or(false, |m| m.saw.contains(&cast.deed)),
        Inferred => cast.deed.is_some() && memo.map_or(false, |m| !m.saw.contains(&cast.deed) && m.named && day - m.last <= 40),
        Peer => match x.life.iter().rev().take(20).copied().find(|&e| {
            let ev = &w.log.events[e.ix()];
            ev.kind == EventKind::Noticed && ev.actor == p && day - ev.day <= 90
        }) {
            Some(e) => {
                cast.ev = e;
                cast.deed = w.log.events[e.ix()].causes[0];
                true
            }
            None => false,
        },
        Kin => w.player.kin.iter().any(|k| k.1 == p),
        KeeperPrayed => match x.life.iter().rev().take(30).copied().find(|&e| {
            let ev = &w.log.events[e.ix()];
            ev.kind == EventKind::Prayer && ev.actor == p && day - ev.day <= 120
        }) {
            Some(e) => {
                cast.ev = e;
                true
            }
            None => false,
        },
        PrayerAnswered => w.log.get(cast.ev).map_or(false, |e| e.kind == EventKind::Prayer && e.b & 1 == 1),
        PrayerUnanswered => w.log.get(cast.ev).map_or(false, |e| e.kind == EventKind::Prayer && e.b & 1 == 0),
    }
}

fn narrate_phrase(w: &World, d: EventId) -> Option<(String, String)> {
    n::deed_phrase(w, &w.log.events[d.ix()])
}

fn voice_fits(w: &World, v: Voice, p: PersonId) -> bool {
    let a = age(w, p);
    let t = w.p(p).traits;
    match v {
        Voice::Any => true,
        Voice::Child => a < 14,
        Voice::Young => (14..30).contains(&a),
        Voice::Adult => (16..60).contains(&a),
        Voice::Elder => a >= 60,
        Voice::Bold => t.bold >= 30,
        Voice::Timid => t.bold <= -30,
        Voice::Trad => t.traditional >= 40,
    }
}

/// Fill the slots of a line; None when the state cannot fill one.
fn fill(w: &World, t: &str, cast: &Cast) -> Option<String> {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let j = rest[i..].find('}')? + i;
        let key = &rest[i + 1..j];
        out.push_str(&slot(w, key, cast)?);
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn slot(w: &World, key: &str, c: &Cast) -> Option<String> {
    let here = w.player.loc;
    let day = w.day;
    let p = c.speaker;
    let memo = mage::memo(w, p);
    let deed = w.log.get(c.deed);
    Some(match key {
        "name" => w.p(p).given.clone(),
        "you" => match memo {
            Some(m) if m.named => mage::persona_name(w, m.persona),
            // a year among them: the village knows its neighbour's name
            _ if w.p(p).home == here && day - w.player.arrived >= DAYS_PER_YEAR => mage::persona(w).name.clone(),
            _ => "旅の方".to_string(),
        },
        "you_name" => mage::persona(w).name.clone(),
        "trade" => mage::trade_name(mage::persona(w).trade).to_string(),
        "place" => n::sname(w, here),
        "kind" => n::kind_word(w.s(here)).to_string(),
        "trouble" => mage::trouble_word(mage::trouble(w, here)?.kind).to_string(),
        "detail" => trouble_detail(w, p)?,
        "sick" => {
            if c.sick.is_none() {
                return None;
            }
            n::person_ref(w, c.sick, RefStyle::KinOf(p), day)
        }
        "dead" => {
            if c.dead.is_none() {
                return None;
            }
            n::person_ref(w, c.dead, RefStyle::KinOf(p), day)
        }
        "deed" => {
            let (_, passive) = n::deed_phrase(w, deed?)?;
            passive
        }
        "deed_done" => {
            let (active, _) = n::deed_phrase(w, deed?)?;
            active
        }
        "told" => {
            let d = deed?;
            match mage::deed_told(w, here, d.id) {
                Some(l) => n::lore_text(w, here, l, day).0.trim_end_matches('。').to_string(),
                None => {
                    let (_, passive) = n::deed_phrase(w, d)?;
                    format!("あの日、{passive}")
                }
            }
        }
        "years" => {
            let then = match (memo, deed) {
                (Some(m), _) if m.recognized > 0 => m.last.min(m.recognized),
                (_, Some(d)) => d.day,
                (Some(m), None) => m.last,
                _ => return None,
            };
            let then = if let (Some(m), true) = (memo, memo.map_or(false, |m| m.recognized > 0)) { m.first.max(0).min(then) } else { then };
            n::kanji(((day - then) / DAYS_PER_YEAR).max(1))
        }
        "you_then" => {
            let ix = match (memo, deed) {
                (Some(m), _) => m.persona,
                (None, Some(d)) => mage::deed_info(d).persona,
                _ => return None,
            };
            mage::persona_label(w, ix)
        }
        "feast" => {
            let f = mage::feast_today(w, here).or_else(|| w.s(here).feasts.iter().copied().find(|f| Some(f.event) == deed.map(|d| d.id)))?;
            mage::feast_name(w, here, &f)
        }
        "saying" => {
            let culture = w.s(here).culture;
            let s = magic::SAYINGS.iter().find(|s| s.culture == culture).or_else(|| magic::SAYINGS.iter().find(|s| s.culture == 255))?;
            s.text.split("――").next().unwrap_or("").trim_end().to_string()
        }
        "keeper" => {
            let k = w.s(here).residents.iter().copied().find(|&r| w.p(r).occupation == Occupation::ShrineKeeper && w.present(r))?;
            w.p(k).given.clone()
        }
        "season_line" => season_line(w, p),
        "work_line" => work_line(w, p),
        "gossip" => gossip(w, p)?,
        "blame" => blame(w, c)?,
        "answer" => magic::comp_words(&mage::trouble(w, here)?.answer?),
        "since_line" => since_line(w, p),
        // how the speaker says "I"
        "i" => {
            let female = w.p(p).sex == Sex::Female;
            match age(w, p) {
                a if a < 14 => if female { "あたし" } else { "ぼく" },
                a if a >= 60 => "わし",
                _ => if female { "あたし" } else { "おれ" },
            }
            .to_string()
        }
        "aftertale" => aftertale(w, c)?,
        "healer" => {
            let e = w.log.get(c.ev)?;
            n::person_ref(w, e.actor, RefStyle::Trade, day)
        }
        "healer_said" => {
            let e = w.log.get(c.ev)?;
            match magic::Outcome::from_code(e.b & 7) {
                magic::Outcome::Took => "熱は少し下がったが、ここから先は自分の手には負えない、と言ってね".to_string(),
                magic::Outcome::Collapsed => "術がうまく形にならなかった、と青い顔をしてね".to_string(),
                magic::Outcome::Spilled => "手もとが狂った、と謝っていったよ".to_string(),
                _ => "やれることはやった、と言ってね".to_string(),
            }
        }
        "ill_days" => {
            if c.sick.is_none() {
                return None;
            }
            let Health::Ill { since, .. } = w.p(c.sick).health else { return None };
            n::kanji((day - since).max(1))
        }
        "peer_deed" => {
            let (_, passive) = n::deed_phrase(w, deed?)?;
            passive
        }
        "told_to" => crate::court::told_line(w, p),
        "kin_open" => kin_open(w, p)?,
        "kin_news" => kin_news(w, p)?,
        "kin_home" => kin_home(w, p)?,
        "power" => {
            let e = w.log.get(c.ev)?;
            w.powers.get(e.a.max(0) as usize)?.name.clone()
        }
        "prayed_when" => {
            let e = w.log.get(c.ev)?;
            let d = day - e.day;
            if d <= 1 { "ゆうべ".to_string() } else if d < 30 { format!("{}日前", n::kanji(d)) } else { format!("{}月ほど前", n::kanji(d / 30)) }
        }
        "prayed_for" => {
            let e = w.log.get(c.ev)?;
            crate::powers::ASKS.get(((e.b >> 1) & 7) as usize)?.1.to_string()
        }
        "keeper_theory" => {
            let e = w.log.get(c.ev)?;
            let pw = w.powers.get(e.a.max(0) as usize)?;
            match pw.temper {
                0 => "さあね。聞いてくださるときは、たいてい聞いてくださる。だめな年は、何かもっと上のほうの都合なんだろうと思うことにしてる",
                1 => "祭りを欠かした年は、まず聞いてくださらない。筋を通される方なんだ",
                2 => "よそのまじないが入った年は、だめだね。焼きもちを焼かれるんだと、先代は言ってた",
                _ => "眠っておられる年があるんだ。起きておられる年なら、聞いてくださる",
            }
            .to_string()
        }
        _ => return None,
    })
}

/// The trouble in the speaker's words, from the state.
fn trouble_detail(w: &World, p: PersonId) -> Option<String> {
    let here = w.player.loc;
    let t = mage::trouble(w, here)?;
    let st = w.s(here);
    let left = magic::before_harvest(w, here);
    let since = n::span_text((w.day - t.since).max(1));
    let ill = st.residents.iter().filter(|&&r| matches!(w.p(r).health, Health::Ill { cause: Reason::Plague, .. })).count() as i32;
    let dead = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.day >= t.since).count() as i32;
    use mage::TroubleKind as K;
    // two ways of putting it, chosen by who is speaking
    let v = Rng::keyed(w.seed, p.0 as u64, t.since as i64, P::TALK).below(2) == 1;
    let base = match t.kind {
        K::Plague if dead > 0 => format!("熱の病が入って{since}になる。もう{}人が死んで、いまも{}人が寝ついてる。次はどこの家かって、皆、戸口を閉めて息をひそめてるよ", n::kanji(dead), n::kanji(ill.max(1))),
        K::Plague => format!("熱の病が入って{since}になる。いま{}人が寝ついてる。まだ誰も死んじゃいないが、時間の問題だって、薬師は言ってる", n::kanji(ill.max(1))),
        K::Drought if v => format!("井戸の水が、毎朝ひと桶ずつ減っていくんだ。{since}降ってない。刈り入れまで{}日ほどあるが、麦はもう白っぽくなってる", n::kanji(left.max(1))),
        K::Drought => format!("{since}、雨らしい雨が降らない。川が細って、麦が立ったまま枯れかけてる。刈り入れまであと{}日ほどだが、このままじゃ蔵が空のまま冬が来る", n::kanji(left.max(1))),
        K::LongRain => format!("{since}、雨がやまない。麦が根から腐りはじめてる。刈り入れまであと{}日ほどだけど、刈るものが残るかどうか", n::kanji(left.max(1))),
        K::Blight => "麦に病が出た。穂が黒くなって、隣の畑へ、隣の畑へと移っていくんだ".to_string(),
        K::Frost => "遅霜にやられた。出たばかりの芽が、ひと晩で茶色くなった".to_string(),
        K::Hail if v => format!("{}、拳ほどの雹が来た。屋根の板まで割れたよ。畑のほうは、見に行くのも嫌になる", ["朝のうちに", "昼ひなかに", "夕方に", "夜中に"][w.log.get(t.event).filter(|e| e.kind == EventKind::Hail).map_or_else(|| crate::presence::hail_slot(w, here, t.since), |e| e.slot).min(3) as usize]),
        K::Hail => "雹が降って、畑が打たれた。穂がみんな折れちまった".to_string(),
        K::Flood => "川があふれて、低い畑が流された。泥をかき出しても、もう今年は間に合わない".to_string(),
        K::Famine => format!("蔵が空になって{since}だ。種麦にまで手をつける家が出てる。子どもらが、落ち穂を探して畑を歩いてるよ"),
        K::Shortage => format!("麦が足りなくなって{since}になる。日に二度の飯が一度になった"),
        K::Fire => {
            let f = w.log.get(st.fire_event)?;
            format!("今朝、{}の家から火が出たんだ。まだ燻ってる", n::person_ref(w, f.actor, RefStyle::Trade, w.day))
        }
        K::HardWinter if v => "道が雪で埋まって、町へも出られない。薪小屋の底が見えてきた".to_string(),
        K::HardWinter => "雪が深くて、薪が尽きかけてる。年寄りのいる家は、夜を越せるかどうかだ".to_string(),
    };
    Some(match home_tail(w, p, t.kind) {
        Some(tail) => format!("{base}。{tail}"),
        None => base,
    })
}

/// What the trouble means in the speaker's own house, from who lives there.
fn home_tail(w: &World, p: PersonId, kind: mage::TroubleKind) -> Option<String> {
    use mage::TroubleKind as K;
    let x = w.p(p);
    if x.household.is_none() {
        return None;
    }
    let day = w.day;
    let members: Vec<PersonId> = w.h(x.household).members.iter().copied().filter(|&q| q != p && w.present(q)).collect();
    let old = members.iter().copied().find(|&q| w.p(q).age_on(day) >= 65);
    let small = members.iter().filter(|&&q| w.p(q).age_on(day) < 6).count() as i32;
    match kind {
        K::HardWinter | K::Plague => {
            if let Some(o) = old {
                return Some(format!("うちにも{}がいる", n::person_ref(w, o, RefStyle::KinOf(p), day)));
            }
            if small > 0 {
                return Some(format!("うちには小さいのが{}人いるんだ", n::kanji(small)));
            }
            None
        }
        _ => {
            if small > 0 {
                Some(format!("うちには小さいのが{}人いるんだ", n::kanji(small)))
            } else {
                None
            }
        }
    }
}

fn season_line(w: &World, p: PersonId) -> String {
    let s = season_of(w.day);
    let i = Rng::keyed(w.seed, p.0 as u64, w.day as i64, P::TALK).below(2);
    match (n::season_name(s), i) {
        ("春", 0) => "ようやく土がゆるんできたね。今年こそ、いい年になるといいが".to_string(),
        ("春", _) => "畦の草が伸びてきた。蜂が出てきたら、もう本当の春だよ".to_string(),
        ("夏", 0) => "蝉がうるさくて、昼寝もできやしない".to_string(),
        ("夏", _) => "日が長いのはありがたいが、畑の草むしりが終わらないよ".to_string(),
        ("秋", 0) => "刈り入れが済んで、ひと息ついたところさ".to_string(),
        ("秋", _) => "朝晩冷えるようになった。そろそろ薪を割っておかないと".to_string(),
        (_, 0) => "寒いね。旅の人は、どこで冬を越すんだい".to_string(),
        _ => "雪が来る前に、町まで塩を買いに行かなくちゃ".to_string(),
    }
}

fn work_line(w: &World, p: PersonId) -> String {
    let x = w.p(p);
    match x.occupation {
        Occupation::Farmer => format!("{}は畦に腰をおろして、鎌の刃を研いでいた。", x.given),
        Occupation::Herder => format!("{}は羊を追っていた。", x.given),
        Occupation::Smith => format!("{}の鍛冶場から、槌の音が響いていた。", x.given),
        Occupation::Weaver => format!("{}は戸口で糸を繰っていた。", x.given),
        Occupation::Fisher => format!("{}は網を繕っていた。", x.given),
        Occupation::Woodcutter => format!("{}は薪を束ねていた。", x.given),
        Occupation::Miller => format!("{}は粉まみれで、袋を担いでいた。", x.given),
        Occupation::Healer => format!("{}は干した薬草を選り分けていた。", x.given),
        Occupation::ShrineKeeper => format!("{}は祠の前を掃いていた。", x.given),
        Occupation::Merchant => format!("{}は荷車の荷を数えていた。", x.given),
        Occupation::Brewer => format!("{}の家から、麦の煮える甘い匂いがしていた。", x.given),
        _ => format!("{}は家の前で、ひと仕事終えたところだった。", x.given),
    }
}

/// The freshest thing the speaker would tell a stranger: from the place's lore.
fn gossip(w: &World, p: PersonId) -> Option<String> {
    let here = w.player.loc;
    let st = w.s(here);
    let l = st.lore.iter().filter(|l| l.stage == Stage::Living).max_by_key(|l| (l.learned, l.event))?;
    let _ = p;
    Some(n::lore_text(w, here, l, w.day).0.trim_end_matches('。').to_string())
}

/// Whom the place blames for a harm (as told here), in the speaker's words.
fn blame(w: &World, c: &Cast) -> Option<String> {
    let here = w.player.loc;
    let ev = w.log.get(c.deed)?;
    if ev.kind != EventKind::Deed {
        // a trouble the traveller stood through
        let dead = if c.dead.is_some() { n::person_ref(w, c.dead, RefStyle::KinOf(c.speaker), w.day) } else { "身内".to_string() };
        return Some(format!("{}で、うちの{dead}が死んだよ", mage::trouble_word(match ev.kind {
            EventKind::EpidemicBegan => mage::TroubleKind::Plague,
            EventKind::Drought => mage::TroubleKind::Drought,
            EventKind::LongRain => mage::TroubleKind::LongRain,
            EventKind::Blight => mage::TroubleKind::Blight,
            EventKind::Famine => mage::TroubleKind::Famine,
            _ => mage::TroubleKind::Shortage,
        })));
    }
    let told = mage::deed_told(w, here, ev.id).map(|l| l.var).unwrap_or(Variant::TRUE);
    Some(match told.who {
        x if told.op != VarOp::WhoSwap || x == PLAYER => "旅の者がいた晩だった。見た者がいる。……あんたじゃないだろうね".to_string(),
        x if x == SHRINE => "山の神さまのお怒りだと、祠の人は言う。何に怒っておられたのかは、誰にも分からない".to_string(),
        x if x == mage::HEAVEN => "誰のせいでもない。そういう巡り合わせだったんだと、皆は言う".to_string(),
        x if x == crate::lore::UNKNOWN_TRAVELLER => "通りすがりの旅の者の仕業だって噂だ".to_string(),
        x if x.ix() < w.persons.len() => format!("{}が呪ったんだって、皆、陰で言ってる。あの家とは昔から揉めてたから", n::person_ref(w, x, RefStyle::Trade, w.day)),
        _ => "誰のせいかなんて、分かるもんか".to_string(),
    })
}

/// What a deed left that one can still point at: a thing made, still kept
/// here; graves; a day kept. None when nothing remains but the story.
fn aftertale(w: &World, c: &Cast) -> Option<String> {
    let here = w.player.loc;
    let d = w.log.get(c.deed)?;
    if let Some((i, sub)) = w.substances.iter().enumerate().find(|(_, s)| s.made == d.id) {
        let keeper = w.households.iter().filter(|h| h.dissolved.is_none() && h.settle == here && h.goods.iter().any(|g| g.sub == i as u16 && g.qty > 0)).map(|h| h.head).min();
        let name = if sub.name.is_empty() { "名もない".to_string() } else { format!("『{}』", sub.name) };
        return Some(match keeper {
            Some(k) if w.p(k).occupation == Occupation::ShrineKeeper => format!("そのかけらが、いまも祠に納めてある。皆は{name}と呼んでる。{}", if sub.props[0] >= 80 { "小さいのに、持つとずしりと重いんだ" } else { "祭りの日だけ、出して見せてくれる" }),
            Some(k) => format!("そのかけらは、いまも{}の家にある。{name}と呼んでる", n::person_ref(w, k, RefStyle::Trade, w.day)),
            None if sub.price > 0 => format!("そのとき出た{name}は、とうに人手に渡って、この{}にはもう無い。町の商人が、ひとかけ銀{}枚で買っていったそうだ", n::kind_word(w.s(here)), n::kanji(sub.price)),
            None => format!("そのとき出た{name}は、もうこの{}には無い", n::kind_word(w.s(here))),
        });
    }
    let dead = crate::narrate::deed_deaths(w, d);
    if dead > 0 {
        return Some(format!("あのとき死んだ{}人の墓が、いまも墓地に並んでる", n::kanji(dead)));
    }
    None
}

/// When the traveller was last among their own people, before this visit: the
/// end of the last stay there, or the day they first left.
fn kin_since(w: &World, home: SettleId) -> Day {
    let now = mage::current_stay(w).map_or(w.day, |s| s.from);
    w.player.stays.iter().filter(|s| s.place == home && s.to < now).map(|s| s.to).max().unwrap_or(0).max(w.player.left_home)
}

/// The opening of a meeting with the traveller's own kin, from who they are and what passed.
fn kin_open(w: &World, p: PersonId) -> Option<String> {
    let role = w.player.kin.iter().find(|k| k.1 == p)?.0;
    let m = mage::memo(w, p)?;
    let last = kin_since(w, w.p(p).home).max(m.first);
    let away = n::kanji(((w.day - last) / DAYS_PER_YEAR).max(1));
    let name = &w.p(p).given;
    let born_after = w.p(p).born > last - 5 * DAYS_PER_YEAR && m.meetings <= 1;
    Some(match role {
        0 => format!("{name}は機の手を止めて、長いあいだあなたを見ていた。「……{away}年ぶりね。痩せたんじゃない」"),
        1 => format!("{name}は斧を下ろし、あなたの顔を見て、それから空を見た。「帰ったか。{away}年だ」"),
        2 => format!("{name}が戸口から顔を出した。「あら。{away}年も便りひとつよこさないで、いまさら」怒った声だったが、目は笑っていた。"),
        3 => format!("{name}は、あなたを見るなり駆けよってきた。「{away}年だぞ。どこをほっつき歩いてた」"),
        4 if born_after => format!("{name}は、あなたを見て首をかしげた。「……もしかして、母の話していた、外へ出ていったきりの人？」"),
        4 => format!("{name}は、あなたを見て目を丸くした。「帰ってきたんだ。{away}年ぶりだよ」"),
        _ => format!("{name}が、木の上から声をかけてきた。「やっぱり。歩き方で分かった。{away}年ぶりだ」"),
    })
}

/// The first words after "ただいま", by who is speaking.
fn kin_home(w: &World, p: PersonId) -> Option<String> {
    let role = w.player.kin.iter().find(|k| k.1 == p)?.0;
    let name = &w.p(p).given;
    Some(match role {
        0 => format!("{name}は、ふっと息を吐いた。「おかえり。……座りなさい。話すことが、たまってるの」"),
        1 => format!("{name}は、黙ってうなずいた。それから、薪を一本あなたに渡した。「手を貸せ。話はそれからだ」"),
        2 => format!("「おかえり、じゃないわよ」{name}はそう言いながら、あなたの荷を奪うように受け取った。"),
        3 => format!("{name}は、あなたの肩をばんと叩いた。「おかえり。……あれから、いろいろあったんだ」"),
        4 => format!("{name}は、照れたように笑った。「おかえりなさい、って言えばいいのかな」"),
        _ => format!("{name}は、あなたの顔をまじまじと見た。「おかえり。……ほんとに、ちっとも変わらないな。こっちもだけど」"),
    })
}

/// What happened among the traveller's kin and their place while they were away
/// (from the record), told from where the speaker stands: each says first what is theirs.
fn kin_news(w: &World, p: PersonId) -> Option<String> {
    let role = w.player.kin.iter().find(|k| k.1 == p)?.0;
    let m = mage::memo(w, p)?;
    let home = w.p(p).home;
    let since = kin_since(w, home).max(m.first);
    let day = w.day;
    let yrs = |d: Day| n::kanji(((day - d) / DAYS_PER_YEAR).max(1));
    // what the speaker has to tell, in their own order
    let mut own: Vec<String> = Vec::new();
    let mut place: Vec<String> = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    let mut taught: Vec<String> = Vec::new();
    let x = w.p(p);
    // the speaker's own marriage and children
    for &e in x.life.iter() {
        let ev = &w.log.events[e.ix()];
        if ev.day <= since {
            continue;
        }
        match ev.kind {
            EventKind::Married => {
                let sp = if ev.actor == p { ev.patient } else { ev.actor };
                if sp.is_some() && sp.ix() < w.persons.len() {
                    own.push(format!("{}年前に、{}と一緒になったんだ", yrs(ev.day), w.p(sp).given));
                }
            }
            EventKind::Widowed => own.push(format!("{}年前に、連れ合いに先立たれた", yrs(ev.day))),
            _ => {}
        }
    }
    // an elf's own years: the long work, and the short-lived friends gone
    own.extend(crate::elves::news(w, p, since));
    let kids: Vec<PersonId> = x.children.iter().copied().filter(|&c| w.p(c).born > since && w.present(c)).collect();
    if let Some(&c) = kids.first() {
        own.push(format!("{}が生まれた。あなたのことは、話にしか聞いていない子だ", w.p(c).given));
    }
    // the kin: a father gone, children born to the others
    let mother = w.player.kin.iter().find(|k| k.0 == 0).map(|k| k.1);
    if let Some(mo) = mother {
        let late = w.p(mo).late_spouse;
        if late.is_some() && w.p(late).died.map_or(false, |d| d > since) {
            let d = w.p(late).died.unwrap();
            let who = if p == mo { "あの人" } else { "父さん" };
            place.push(format!("{who}は{}年前に逝った", yrs(d)));
        }
    }
    for &(_, q) in &w.player.kin {
        if q == p {
            continue;
        }
        if let Some(&c) = w.p(q).children.iter().find(|&&c| w.p(c).born > since && w.present(c)) {
            place.push(format!("{}のところに{}が生まれた", w.p(q).given, w.p(c).given));
            break;
        }
    }
    // the place: who died, who took a pupil, who went away (named)
    let mut deaths = 0;
    let mut pupils = 0;
    for &e in w.log.at(home).iter().rev() {
        let ev = &w.log.events[e.ix()];
        if ev.day <= since {
            break;
        }
        match ev.kind {
            EventKind::Died if deaths < 1 && ev.actor.is_some() && w.p(ev.actor).born < since && !w.player.kin.iter().any(|k| k.1 == ev.actor) => {
                deaths += 1;
                gone.push(format!("{}が、{}年前に亡くなった", w.p(ev.actor).given, yrs(ev.day)));
            }
            EventKind::Pupil if pupils < 1 => {
                pupils += 1;
                taught.push(format!("{}が{}を見習いにとった", w.p(ev.actor).given, w.p(ev.patient).given));
            }
            _ => {}
        }
    }
    // the power of the place, as those who tend it see it
    let power = crate::powers::power_at(w, home).map(|k| &w.powers[k as usize]);
    let power_line = power.map(|pw| {
        let since_ans = if pw.answered > 0 { format!("最後に願いを聞いてくださったのは{}年前だ", yrs(pw.answered)) } else { "願いを聞いてくださったという話は、とんと聞かない".to_string() };
        format!("{}は、{}", pw.name, since_ans)
    });
    let mut parts: Vec<String> = Vec::new();
    // each says what is theirs to tell: the mother the family, the father the
    // shrine and the dead, the others their own lives and the village's practice
    match role {
        0 => {
            parts.extend(place.iter().take(2).cloned());
            // (the dead are the father's to tell, when he is there to tell it)
            if parts.is_empty() && !w.player.kin.iter().any(|k| k.0 == 1 && w.present(k.1)) {
                parts.extend(gone.iter().take(1).cloned());
            }
            if parts.is_empty() {
                parts.extend(taught.iter().take(1).cloned());
            }
        }
        1 => {
            if let Some(l) = power_line {
                parts.push(l);
            }
            parts.extend(gone.iter().take(1).cloned());
        }
        2 | 3 => {
            parts.extend(own.iter().take(2).cloned());
            if parts.is_empty() {
                parts.extend(taught.iter().take(1).cloned());
            }
        }
        _ => {
            parts.extend(own.iter().take(1).cloned());
            parts.extend(taught.iter().take(1).cloned());
        }
    }
    // an elf parent speaks of their own work too: it is what an elf's years are made of
    if matches!(role, 0 | 1) && x.folk == crate::folk::ELF && parts.len() < 3 {
        parts.extend(own.iter().take(1).cloned());
    }
    // no one says nothing changed while there is news to tell: they tell what is theirs, or what they heard
    if parts.is_empty() {
        let others_tell = |r: u8| w.player.kin.iter().any(|k| k.0 == r && k.1 != p && w.present(k.1) && w.p(k.1).home == home);
        parts.extend(own.iter().take(1).cloned());
        if parts.is_empty() {
            parts.extend(taught.iter().take(1).cloned());
        }
        if parts.is_empty() && !others_tell(1) {
            parts.extend(gone.iter().take(1).cloned());
        }
        if parts.is_empty() && !others_tell(0) {
            parts.extend(place.iter().take(1).cloned());
        }
        if parts.is_empty() && (!gone.is_empty() || !place.is_empty()) {
            parts.push("ほかのことは、もう聞いたでしょう。わたしのほうは、変わりなく暮らしていた".to_string());
        }
    }
    if parts.is_empty() {
        parts.push(match role {
            0 => "ここは何も変わらない。あなたが出ていった日のままよ".to_string(),
            1 => "何も変わらん。森は森だ".to_string(),
            2 => "こっちは相変わらずよ。あなたの話をしない日のほうが多かったけど".to_string(),
            3 => format!("変わったことなんか、何もないよ。ここじゃ{}年なんて、まばたきみたいなもんだ", yrs(since)),
            4 => "わたしは、何も。ずっとここにいたから".to_string(),
            _ => "こっちは何も。外の話を聞かせてくれよ".to_string(),
        });
    }
    Some(parts.join("。"))
}

/// What became of the place since the speaker last saw the traveller: the
/// people they both knew, and the speaker's own life since — named, not counted.
fn since_line(w: &World, p: PersonId) -> String {
    let here = w.player.loc;
    // the day they last saw the traveller, before today's meeting (a recognition remembers how long ago)
    let then = w.log.at(here).iter().rev().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Recognized && e.actor == p).map(|e| e.day - e.a * DAYS_PER_YEAR).unwrap_or_else(|| mage::memo(w, p).map_or(w.day, |m| m.last));
    let mut parts: Vec<String> = Vec::new();
    if let Some(f) = w.s(here).feasts.first() {
        parts.push(format!("毎年、{}をやってるよ", mage::feast_name(w, here, f)));
    }
    let gone: Vec<String> = mage::memo(w, p).map(|_| w.player.met.iter().copied().filter(|&q| q.ix() < w.persons.len() && w.p(q).died.map_or(false, |d| d > then) && w.p(q).home == here).take(2).map(|q| w.p(q).given.clone()).collect()).unwrap_or_default();
    if !gone.is_empty() {
        parts.push(if gone.len() == 1 { format!("あんたが会った{}は、もういない", gone[0]) } else { format!("あんたが会った{}も、もういない", gone.join("も")) });
    }
    // the speaker's own: who they buried, who was born to them
    let x = w.p(p);
    let lost: Vec<PersonId> = [x.late_spouse, x.mother, x.father].into_iter().filter(|&q| q.is_some() && w.p(q).died.map_or(false, |d| d > then)).collect();
    if let Some(&q) = lost.first() {
        let years = (w.day - w.p(q).died.unwrap()) / DAYS_PER_YEAR;
        let when = if years <= 0 { "去年".to_string() } else { format!("{}年前", n::kanji(years)) };
        parts.push(format!("{}は{when}に送った", n::person_ref(w, q, RefStyle::KinOf(p), w.day)));
    }
    let kids: Vec<PersonId> = x.children.iter().copied().filter(|&c| w.p(c).born > then).collect();
    let grand: Vec<PersonId> = x.children.iter().flat_map(|&c| w.p(c).children.clone()).filter(|&g| w.p(g).born > then && w.present(g)).collect();
    if !grand.is_empty() {
        let g = grand[grand.len() - 1];
        parts.push(if grand.len() == 1 { format!("孫ができたよ。{}っていうんだ", w.p(g).given) } else { format!("孫が{}人できた。いちばん下は{}だ", n::kanji(grand.len() as i32), w.p(g).given) });
    } else if let Some(&c) = kids.last() {
        parts.push(format!("あのあと{}が生まれてね。もう{}になる", w.p(c).given, if w.p(c).age_on(w.day) >= 16 { "一人前" } else { "手伝いくらいはできる歳" }));
    }
    // the place: who keeps the healing now
    if let Some(h) = crate::gift::healer_of(w, here) {
        if w.p(h).born > then - 10 * DAYS_PER_YEAR {
            parts.push(format!("いまは{}が、この{}の治し手だ。あんたが来た頃は、まだ子どもだった", w.p(h).given, n::kind_word(w.s(here))));
        }
    }
    if parts.is_empty() {
        parts.push("あれから、たいして変わっちゃいないよ".to_string());
    }
    parts.join("。")
}

// ----- playing a scene -------------------------------------------------------------------------------

#[derive(Clone, Debug, serde::Serialize)]
pub struct Said {
    pub scene: String,
    pub beat: String,
    pub speaker: u32,
    pub lines: Vec<String>,
    pub choices: Vec<(String, String)>,
    /// A working the traveller thought of (for the client to `compose`/`cast`).
    pub offer: Option<Comp>,
    /// Whom the offered working is for (a person), or NONE for the whole place.
    pub offer_target: PersonId,
    /// What the offered working answers: the trouble's key (plague, famine, ...) or "sick".
    pub offer_for: String,
    /// The event behind it (the trouble's, or the illness's onset), if any.
    pub offer_event: EventId,
    /// A folk working the speaker would show (for `analyse`).
    pub watch: Option<String>,
    pub ended: bool,
}

fn scene_def(id: &str) -> Option<&'static SceneDef> {
    SCENES.iter().find(|s| s.id == id)
}

/// The line said: among those whose voice and conditions fit, the most
/// particular kind (conditioned, then a particular voice, then anyone's);
/// among equals, the speaker's own (so two people do not say the same words).
fn pick_line(w: &World, lines: &[Line], cast: &mut Cast) -> Option<String> {
    let mut fits: Vec<(u8, String, Cast)> = Vec::new();
    for ln in lines {
        if !voice_fits(w, ln.v, cast.speaker) {
            continue;
        }
        let mut c2 = cast.clone();
        if !ln.when.iter().all(|&c| holds(w, c, &mut c2)) {
            continue;
        }
        if let Some(t) = fill(w, ln.t, &c2) {
            // more conditions first, then a particular voice before any voice
            let rank = (6u8.saturating_sub(ln.when.len() as u8)) * 2 + (ln.v == Voice::Any) as u8;
            fits.push((rank, t, c2));
        }
    }
    let best = fits.iter().map(|f| f.0).min()?;
    let top: Vec<&(u8, String, Cast)> = fits.iter().filter(|f| f.0 == best).collect();
    let i = Rng::keyed(w.seed, cast.speaker.0 as u64, w.day as i64, P::TALK + 2).below(top.len() as u32) as usize;
    let (_, t, c2) = top[i].clone();
    *cast = c2;
    Some(t)
}

fn choices_of(w: &World, b: &Beat, cast: &Cast) -> Vec<(String, String)> {
    b.choices
        .iter()
        .filter(|c| {
            let mut c2 = cast.clone();
            c.gate.iter().all(|&g| holds(w, g, &mut c2))
        })
        .filter_map(|c| fill(w, c.text, cast).map(|t| (c.key.to_string(), t)))
        .collect()
}

/// The scene a person would play with the traveller now, if any (and its cast).
pub fn scene_for(w: &World, p: PersonId) -> Option<(&'static SceneDef, Cast)> {
    if !w.present(p) || w.p(p).home != w.player.loc || age(w, p) < 6 {
        return None;
    }
    for s in SCENES {
        let mut cast = Cast { speaker: p, ..Cast::default() };
        if !s.when.iter().all(|&c| holds(w, c, &mut cast)) {
            continue;
        }
        // played already with this person this stay
        let since = mage::current_stay(w).map_or(0, |st| st.from);
        if w.player.played.iter().any(|(id, q, at, d)| id == s.id && *q == p && *at == w.player.loc && *d >= since) {
            continue;
        }
        let mut c2 = cast.clone();
        if pick_line(w, s.beats[0].lines, &mut c2).is_some() {
            return Some((s, cast));
        }
    }
    None
}

fn store(w: &mut World, scene: &str, beat: &str, cast: &Cast) {
    let roles = vec![("deed".to_string(), PersonId(cast.deed.0)), ("sick".to_string(), cast.sick), ("dead".to_string(), cast.dead), ("ev".to_string(), PersonId(cast.ev.0))];
    w.player.conv = Some(Conv { person: cast.speaker, scene: scene.to_string(), beat: beat.to_string(), day: w.day, roles });
}

fn restore(w: &World) -> Option<Cast> {
    let c = w.player.conv.as_ref()?;
    let role = |k: &str| c.roles.iter().find(|r| r.0 == k).map_or(PersonId::NONE, |r| r.1);
    Some(Cast { speaker: c.person, deed: EventId(role("deed").0), sick: role("sick"), dead: role("dead"), ev: EventId(role("ev").0) })
}

/// Speak to someone here: a scene if one fits, otherwise small talk.
pub fn talk(w: &mut World, p: PersonId) -> Result<Said, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".to_string());
    }
    if p.is_none() || p.ix() >= w.persons.len() || !w.present(p) || w.p(p).home != w.player.loc {
        return Err("that person is not here".to_string());
    }
    // face to face, an old acquaintance looks twice
    if mage::memo(w, p).map_or(false, |m| m.recognized <= m.last) {
        mage::try_recognize(w, p, 1);
    }
    match scene_for(w, p) {
        Some((s, mut cast)) => {
            let b = &s.beats[0];
            let line = pick_line(w, b.lines, &mut cast).unwrap_or_default();
            let choices = choices_of(w, b, &cast);
            w.player.played.push((s.id.to_string(), p, w.player.loc, w.day));
            if w.player.played.len() > 400 {
                w.player.played.remove(0);
            }
            mage::meet(w, p);
            store(w, s.id, b.id, &cast);
            Ok(Said { scene: s.id.to_string(), beat: b.id.to_string(), speaker: p.0, lines: vec![line], choices, offer: None, offer_target: PersonId::NONE, offer_for: String::new(), offer_event: EventId::NONE, watch: None, ended: false })
        }
        None => {
            let line = small_talk(w, p);
            mage::meet(w, p);
            w.player.conv = None;
            Ok(Said { scene: "small_talk".to_string(), beat: String::new(), speaker: p.0, lines: vec![line], choices: Vec::new(), offer: None, offer_target: PersonId::NONE, offer_for: String::new(), offer_event: EventId::NONE, watch: None, ended: true })
        }
    }
}

/// Answer in the running scene.
pub fn say(w: &mut World, key: &str) -> Result<Said, String> {
    let conv = w.player.conv.clone().ok_or("no one is talking with you")?;
    let mut cast = restore(w).ok_or("no one is talking with you")?;
    if !w.present(cast.speaker) || w.p(cast.speaker).home != w.player.loc || conv.day != w.day {
        w.player.conv = None;
        return Err("they are no longer here".to_string());
    }
    let s = scene_def(&conv.scene).ok_or("unknown scene")?;
    let b = s.beats.iter().find(|b| b.id == conv.beat).ok_or("unknown beat")?;
    let offered = choices_of(w, b, &cast);
    if !offered.iter().any(|c| c.0 == key) {
        return Err(format!("not a choice now (one of {})", offered.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let ch = b.choices.iter().find(|c| c.key == key).unwrap();
    let mut out = Said { scene: s.id.to_string(), beat: String::new(), speaker: cast.speaker.0, lines: Vec::new(), choices: Vec::new(), offer: None, offer_target: PersonId::NONE, offer_for: String::new(), offer_event: EventId::NONE, watch: None, ended: false };
    for &a in ch.acts {
        act(w, a, &cast, &mut out);
    }
    if let Some(t) = pick_line(w, ch.reply, &mut cast) {
        out.lines.push(t);
    }
    match s.beats.iter().find(|b| b.id == ch.next) {
        Some(nb) if !ch.next.is_empty() => {
            if let Some(t) = pick_line(w, nb.lines, &mut cast) {
                out.lines.push(t);
            }
            out.choices = choices_of(w, nb, &cast);
            out.beat = nb.id.to_string();
            store(w, s.id, nb.id, &cast);
        }
        _ => {
            out.ended = true;
            w.player.conv = None;
        }
    }
    Ok(out)
}

fn act(w: &mut World, a: Act, cast: &Cast, out: &mut Said) {
    let p = cast.speaker;
    let here = w.player.loc;
    let persona = w.player.persona;
    match a {
        Name => mage::meet(w, p).named = true,
        Regard(v) => mage::add_regard(w, p, v as i32),
        Awe(v) => mage::add_awe(w, p, v as i32),
        Fear(v) => mage::add_fear(w, p, v as i32),
        Promise => {
            let ev = w.ev(EventKind::Promised, here).actor(PLAYER).patient(p).b(persona as i32).sig(1).reason(Reason::Custom);
            let id = w.commit(ev);
            mage::meet(w, p).promise = id;
        }
        Vow => {
            if !w.log.at(here).iter().any(|&e| w.log.events[e.ix()].kind == EventKind::Promised && w.log.events[e.ix()].patient == p && w.log.events[e.ix()].a == 1 && w.day - w.log.events[e.ix()].day < 30) {
                let ev = w.ev(EventKind::Promised, here).actor(PLAYER).patient(p).a(1).b(persona as i32).sig(1).reason(Reason::Custom);
                w.commit(ev);
            }
        }
        Confide => {
            let ev = w.ev(EventKind::Confided, here).actor(PLAYER).patient(p).b(persona as i32).sig(1).reason(Reason::Custom);
            w.commit(ev);
            mage::meet(w, p).secret = true;
        }
        Suspect(k) => {
            let mut ev = w.ev(EventKind::Suspected, here).actor(p).patient(PLAYER).a(k as i32).b(cast.deed.0 as i32).sig(2).reason(Reason::Custom);
            if cast.deed.is_some() {
                ev = ev.cause(cast.deed);
            }
            w.commit(ev);
        }
        Credit(took) => {
            let ev = w.ev(EventKind::Credit, here).actor(p).a(cast.deed.0 as i32).b(took as i32).sig(2).reason(Reason::Custom).cause(cast.deed);
            w.commit(ev);
            if took == 0 {
                // the keeper says it was not their doing: the story here drifts back toward a stranger
                if let Some(l) = w.sm(here).lore.iter_mut().find(|l| l.event == cast.deed) {
                    if l.var.op == VarOp::WhoSwap {
                        l.var.who = crate::lore::UNKNOWN_TRAVELLER;
                    }
                }
            }
        }
        Offer => {
            if let Some(t) = mage::trouble(w, here) {
                out.offer = t.answer;
                out.offer_for = mage::trouble_key(t.kind).to_string();
                out.offer_event = t.event;
            }
        }
        Watch => out.watch = magic::folk_here(w).iter().find(|x| x.1 == p).map(|x| magic::FOLK[x.0].key.to_string()),
        OfferHeal => {
            if cast.sick.is_some() {
                out.offer = Some(Comp::new(magic::O_ADD, magic::Q_LIFE, magic::S_PERSON, magic::D_INSTANT, 2));
                out.offer_target = cast.sick;
                out.offer_for = "sick".to_string();
            }
        }
        Gift => {
            let h = w.p(p).household;
            if w.h(h).wealth > 0 {
                w.hm(h).wealth -= 1;
            }
        }
    }
}

// ----- small talk ------------------------------------------------------------------------------------

/// A passer-by's few words, assembled from what they and the place are living through.
pub fn small_talk(w: &World, p: PersonId) -> String {
    let x = w.p(p);
    let here = w.player.loc;
    let a = age(w, p);
    let mut rng = Rng::keyed(w.seed, p.0 as u64, w.day as i64, P::TALK + 1);
    let hello = match (w.player.slot, a) {
        (_, 0..=13) => "",
        (0, _) => "おはよう、旅の人。",
        (3, _) => "こんな夜更けに、どうしたね。",
        (2, _) => "もう日が暮れるよ。宿は決まったかい。",
        _ => ["やあ、旅の人。", "おや、見ない顔だね。", ""][rng.below(3) as usize],
    };
    let fact: String = if let Some(f) = mage::feast_today(w, here) {
        format!("「今日は{}だよ」", mage::feast_name(w, here, &f))
    } else if let Some(t) = mage::trouble(w, here) {
        match rng.below(2) {
            0 => format!("「{}で、どこの家も参ってるよ」", mage::trouble_word(t.kind)),
            _ => format!("「{}さえなけりゃねえ」", mage::trouble_word(t.kind)),
        }
    } else if let Some(&e) = x.life.iter().rev().find(|&&e| {
        let ev = &w.log.events[e.ix()];
        w.day - ev.day <= 60 && matches!(ev.kind, EventKind::Born | EventKind::Married | EventKind::Died)
    }) {
        let ev = &w.log.events[e.ix()];
        match ev.kind {
            EventKind::Born if ev.actor != p => "「うちに子が生まれたばかりでね。夜泣きで寝られやしない」".to_string(),
            EventKind::Married => "「この春、所帯を持ったばかりなんだ」".to_string(),
            EventKind::Died if ev.actor != p => "「……うちは、身内を送ったばかりでね」".to_string(),
            _ => format!("「{}」", season_line(w, p)),
        }
    } else {
        format!("「{}」", season_line(w, p))
    };
    if a < 14 {
        return format!("子どもが、物珍しそうにあなたを見上げた。{}は、何か言いたそうにして、走っていった。", x.given);
    }
    // one breath: the greeting and what is on their mind, in a single quote
    let fact = fact.trim_start_matches('「').trim_end_matches('」');
    format!("{}あなたに気づくと、顔を上げた。「{hello}{fact}」", work_line(w, p))
}

/// Who here has something to say to the traveller, and which scene: for the
/// scene view. The few with the most reason come forward: at most two for one
/// scene (one for a scene a single voice carries), five in all.
pub fn approaches(w: &World) -> Vec<(PersonId, &'static str)> {
    let here = w.player.loc;
    let mut found: Vec<(i32, PersonId, &'static str)> = Vec::new();
    for &r in &w.s(here).residents {
        if let Some((s, c)) = scene_for(w, r) {
            if s.id == "quiet" {
                continue;
            }
            let m = mage::memo(w, r);
            // how much reason they have: a sick one at home, a dead one, what they saw, how they feel
            let why = (c.sick.is_some() as i32) * 40 + (c.dead.is_some() as i32) * 50 + m.map_or(0, |m| m.saw.len() as i32 * 20 + (m.regard as i32).abs() / 2 + m.fear as i32 / 2) + w.p(r).traits.sociable as i32 / 4 + w.p(r).traits.bold as i32 / 8;
            // a grievance or a grave comes forward first
            let why = why + if matches!(s.id, "let_down" | "aftermath" | "idle_reproach") { 80 } else { 0 };
            found.push((why, r, s.id));
        }
    }
    found.sort_by_key(|&(why, r, _)| (std::cmp::Reverse(why), r));
    let mut v: Vec<(PersonId, &'static str)> = Vec::new();
    for (_, r, id) in found {
        let per = if matches!(id, "plea" | "grateful" | "aftermath" | "return_known") { 2 } else { 1 };
        if v.iter().filter(|x| x.1 == id).count() < per && v.len() < 5 {
            v.push((r, id));
        }
    }
    v
}
