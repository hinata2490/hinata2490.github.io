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
                lw(Any, &[KnowsYou], "{name}が戸口に立って、あなたを待っていた。「{deed}。……あんただってことは、うちの者は皆知ってる。礼を言わせておくれ」"),
                lw(Child, &[], "{name}が駆けてきた。「ねえ、聞いた？ {deed}。祠の神さまのおかげなんだって」"),
                l(Any, "{name}は、あなたを見ると顔をほころばせた。「不思議なこともあるもんだね。{deed}。祠にお礼を上げてきたところさ」"),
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
                lw(Any, &[Harmful], "{name}は、あなたが{place}は初めてだと知ると、声を落とした。「この{kind}じゃ、よそから来た人には一度は話すことにしてるんだ。{told}」"),
                lw(Elder, &[Kindly], "{name}は、焚き火の向こうで若い者たちに話して聞かせていた。「――{told}」そして、あなたに気づいて手招きした。「旅の人も聞いていきな。この{kind}の昔話さ」"),
                lw(Any, &[Kindly], "{name}は、あなたが{place}は初めてだと知ると、得意げに言った。「この{kind}には、こんな話があるんだ。{told}」"),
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
                lw(Elder, &[HasSick], "{name}は戸口の柱にすがって、あなたの荷を見た。「{trade}さんかね。……{trouble}で畑はこのざまだし、うちの{sick}は熱が下がらん。悪いことは重なるもんだ」"),
                lw(Any, &[HasSick], "{name}が、通りかかったあなたを呼び止めた。「旅の{trade}さんだろう。悪いときに来たね。{trouble}で畑はこのありさまだし、うちの{sick}は、もう幾日も起き上がれない。……よその土地の知恵で、何かないかね」"),
                l(Trad, "{name}は空を見上げてから、あなたを見た。「よそから来た人なら知らんだろうが、{trouble}でな。この{kind}は、もう神頼みしかない」"),
                l(Timid, "{name}は、話しかけていいものか迷うように、何度かあなたの前を行き来した。「あの……{trade}さん。{trouble}のこと、何か、よその土地の知恵はありませんか」"),
                l(Any, "{name}があなたの荷を見て、話しかけてきた。「{trade}さんか。悪いときに来たね。{trouble}で、この{kind}はどこも参ってるんだ」"),
            ],
            choices: &[
                Choice { key: "ask", text: "何があったのか、聞かせてくれ", gate: &[], acts: &[Regard(3)], reply: &[], next: "tell" },
                Choice { key: "name", text: "{you_name}という。草を少し扱っている", gate: &[], acts: &[Name, Regard(5)], reply: &[], next: "tell" },
                Choice { key: "promise_help", text: "今夜、やれるだけのことをしてみよう", gate: &[KnowsAnswer], acts: &[Offer, Vow, Regard(8)], reply: &[l(Trad, "{name}は眉をひそめた。「まじないなら、祠の人に頼むよ。……でもまあ、薬草なら、ありがたくもらっておこう」"), l(Any, "{name}は、すがるような目であなたを見た。「本当かい。何でもいい、頼むよ」")], next: "" },
                Choice { key: "decline", text: "すまないが、私にはどうにもできない", gate: &[], acts: &[Regard(-8)], reply: &[l(Any, "「……そうだよな。旅の人に頼むことじゃなかった」{name}は目を伏せた。")], next: "" },
            ],
        }, Beat {
            id: "tell",
            lines: &[l(Any, "「{detail}」{name}はそう言って、深いため息をついた。")],
            choices: &[
                Choice { key: "promise_help", text: "今夜、やれるだけのことをしてみよう", gate: &[KnowsAnswer], acts: &[Offer, Vow, Regard(8)], reply: &[l(Any, "{name}は、半ば信じていない顔で、それでも頭を下げた。")], next: "" },
                Choice { key: "ask_shrine", text: "祠では、何と言っている？", gate: &[HasKeeper], acts: &[], reply: &[l(Any, "「祠の{keeper}が、毎晩お祈りしてくれてる。……効いてるのかどうかは、分からないけどね」")], next: "" },
                Choice { key: "leave", text: "……気の毒に", gate: &[], acts: &[Regard(-2)], reply: &[], next: "" },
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
    // ---- an ordinary day
    SceneDef {
        id: "quiet",
        when: &[NoTrouble, IsAdult],
        beats: &[Beat {
            id: "open",
            lines: &[
                lw(Any, &[Feast], "{name}は晴れ着を着ていた。「今日は{feast}だよ。旅の人も、あとで顔を出すといい」"),
                l(Elder, "{name}は日だまりに腰をおろしていた。{work_line}「{season_line}」"),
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
    Some(match t.kind {
        K::Plague if dead > 0 => format!("熱の病が入って{since}になる。もう{}人が死んで、いまも{}人が寝ついてる。次はどこの家かって、皆、戸口を閉めて息をひそめてるよ", n::kanji(dead), n::kanji(ill.max(1))),
        K::Plague => format!("熱の病が入って{since}になる。いま{}人が寝ついてる。まだ誰も死んじゃいないが、時間の問題だって、薬師は言ってる", n::kanji(ill.max(1))),
        K::Drought => format!("{since}、雨らしい雨が降らない。川が細って、麦が立ったまま枯れかけてる。刈り入れまであと{}日ほどだが、このままじゃ蔵が空のまま冬が来る", n::kanji(left.max(1))),
        K::LongRain => format!("{since}、雨がやまない。麦が根から腐りはじめてる。刈り入れまであと{}日ほどだけど、刈るものが残るかどうか", n::kanji(left.max(1))),
        K::Blight => "麦に病が出た。穂が黒くなって、隣の畑へ、隣の畑へと移っていくんだ".to_string(),
        K::Frost => "遅霜にやられた。出たばかりの芽が、ひと晩で茶色くなった".to_string(),
        K::Hail => "雹が降って、畑が打たれた。穂がみんな折れちまった".to_string(),
        K::Flood => "川があふれて、低い畑が流された。泥をかき出しても、もう今年は間に合わない".to_string(),
        K::Famine => format!("蔵が空になって{since}だ。種麦にまで手をつける家が出てる。子どもらが、落ち穂を探して畑を歩いてるよ"),
        K::Shortage => format!("麦が足りなくなって{since}になる。日に二度の飯が一度になった"),
        K::Fire => {
            let f = w.log.get(st.fire_event)?;
            format!("今朝、{}の家から火が出たんだ。まだ燻ってる", n::person_ref(w, f.actor, RefStyle::Trade, w.day))
        }
        K::HardWinter => "雪が深くて、薪が尽きかけてる。年寄りのいる家は、夜を越せるかどうかだ".to_string(),
    })
    .map(|s| {
        let _ = p;
        s
    })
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

/// What became of the place since the speaker last saw the traveller.
fn since_line(w: &World, p: PersonId) -> String {
    let here = w.player.loc;
    // the day they last saw the traveller, before today's meeting (a recognition remembers how long ago)
    let then = w.log.at(here).iter().rev().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Recognized && e.actor == p).map(|e| e.day - e.a * DAYS_PER_YEAR).unwrap_or_else(|| mage::memo(w, p).map_or(w.day, |m| m.last));
    let deaths = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.day > then).count();
    let births = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Born && e.day > then).count();
    let mut parts: Vec<String> = Vec::new();
    if let Some(f) = w.s(here).feasts.first() {
        parts.push(format!("毎年、{}をやってるよ", mage::feast_name(w, here, f)));
    }
    let gone: Vec<String> = mage::memo(w, p).map(|_| w.player.met.iter().copied().filter(|&q| q.ix() < w.persons.len() && w.p(q).died.map_or(false, |d| d > then) && w.p(q).home == here).take(2).map(|q| w.p(q).given.clone()).collect()).unwrap_or_default();
    if !gone.is_empty() {
        parts.push(if gone.len() == 1 { format!("あんたが会った{}は、もういない", gone[0]) } else { format!("あんたが会った{}も、もういない", gone.join("も")) });
    }
    if deaths + births > 0 {
        let more = if births > deaths + deaths / 5 { "人は増えたよ" } else if deaths > births + births / 5 { "人は減った" } else { "差し引きで、まあ同じくらいだ" };
        parts.push(format!("あれから、この{}では{}人を見送って、{}人が生まれた。{}", n::kind_word(w.s(here)), n::kanji(deaths as i32), n::kanji(births as i32), more));
    } else {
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
    /// A folk working the speaker would show (for `analyse`).
    pub watch: Option<String>,
    pub ended: bool,
}

fn scene_def(id: &str) -> Option<&'static SceneDef> {
    SCENES.iter().find(|s| s.id == id)
}

fn pick_line(w: &World, lines: &[Line], cast: &mut Cast) -> Option<String> {
    for ln in lines {
        if !voice_fits(w, ln.v, cast.speaker) {
            continue;
        }
        let mut c2 = cast.clone();
        if !ln.when.iter().all(|&c| holds(w, c, &mut c2)) {
            continue;
        }
        if let Some(t) = fill(w, ln.t, &c2) {
            *cast = c2;
            return Some(t);
        }
    }
    None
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
        let mut cast = Cast { speaker: p, deed: EventId::NONE, sick: PersonId::NONE, dead: PersonId::NONE };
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
    let roles = vec![("deed".to_string(), PersonId(cast.deed.0)), ("sick".to_string(), cast.sick), ("dead".to_string(), cast.dead)];
    w.player.conv = Some(Conv { person: cast.speaker, scene: scene.to_string(), beat: beat.to_string(), day: w.day, roles });
}

fn restore(w: &World) -> Option<Cast> {
    let c = w.player.conv.as_ref()?;
    let role = |k: &str| c.roles.iter().find(|r| r.0 == k).map_or(PersonId::NONE, |r| r.1);
    Some(Cast { speaker: c.person, deed: EventId(role("deed").0), sick: role("sick"), dead: role("dead") })
}

/// Speak to someone here: a scene if one fits, otherwise small talk.
pub fn talk(w: &mut World, p: PersonId) -> Result<Said, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".to_string());
    }
    if p.is_none() || p.ix() >= w.persons.len() || !w.present(p) || w.p(p).home != w.player.loc {
        return Err("that person is not here".to_string());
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
            Ok(Said { scene: s.id.to_string(), beat: b.id.to_string(), speaker: p.0, lines: vec![line], choices, offer: None, watch: None, ended: false })
        }
        None => {
            let line = small_talk(w, p);
            mage::meet(w, p);
            w.player.conv = None;
            Ok(Said { scene: "small_talk".to_string(), beat: String::new(), speaker: p.0, lines: vec![line], choices: Vec::new(), offer: None, watch: None, ended: true })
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
    let mut out = Said { scene: s.id.to_string(), beat: String::new(), speaker: cast.speaker.0, lines: Vec::new(), choices: Vec::new(), offer: None, watch: None, ended: false };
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
        Offer => out.offer = mage::trouble(w, here).and_then(|t| t.answer),
        Watch => out.watch = magic::folk_here(w).iter().find(|x| x.1 == p).map(|x| magic::FOLK[x.0].key.to_string()),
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
        (_, 0..=13) => "子どもが、物珍しそうにあなたを見上げた。",
        (0, _) => "「おはよう、旅の人」",
        (3, _) => "「こんな夜更けに、どうしたね」",
        (2, _) => "「もう日が暮れるよ。宿は決まったかい」",
        _ => "「やあ、旅の人」",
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
        return format!("{hello}{}は、何か言いたそうにして、走っていった。", x.given);
    }
    format!("{}{}は{}", work_line(w, p), x.given, format!("言った。{hello}{fact}").replacen("言った。「", "言った。「", 1))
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
