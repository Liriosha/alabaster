use calcite_protocol::configuration;

use super::commands::run;
use super::join::Session;
use super::login::{self, Scenario, Send, hello};
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const JOINER: &str = "Dialoguer";

const DIALOG_COMMANDS: &[&str] = &[
    "dialog show @s dialogtest:hello",
    "dialog show @s dialogtest:ask",
    "dialog show @s dialogtest:form",
    "dialog show @s dialogtest:menu",
    "dialog show @s dialogtest:links",
    "dialog show @s minecraft:server_links",
    "dialog show @s {type:\"minecraft:notice\",title:\"Inline\"}",
    "dialog show @s {type:\"minecraft:confirmation\",title:\"Q\",yes:{label:\"Y\"},no:{label:\"N\",width:20}}",
    "dialog show @s {type:\"minecraft:dialog_list\",title:\"L\",dialogs:[\"dialogtest:hello\"]}",
    "dialog show @s {type:\"minecraft:dialog_list\",title:\"L\",dialogs:[\"dialogtest:nope\"]}",
    "dialog show @s {type:\"minecraft:notice\",title:\"P\",pause:true,after_action:\"none\"}",
    "dialog show @s 5",
    "dialog show @s {type:\"minecraft:notice\",title:\"U\",action:{label:\"go\",action:{type:\"minecraft:open_url\",url:\"https://example.com/a?b=c#d\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"U\",action:{label:\"go\",action:{type:\"minecraft:open_url\",url:\"example.com\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"U\",action:{label:\"go\",action:{type:\"minecraft:open_url\",url:\"ftp://example.com\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"U\",action:{label:\"go\",action:{type:\"minecraft:open_url\",url:\"http://exa mple.com\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"U\",action:{label:\"go\",action:{type:\"minecraft:open_url\",url:\"HTTPS://[::1]:80/%zz\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"C\",action:{label:\"go\",action:{type:\"minecraft:run_command\",command:\"say hi\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"C\",action:{label:\"go\",action:{type:\"minecraft:run_command\",command:\"say \\u00a7a\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"C\",action:{label:\"go\",action:{type:\"minecraft:suggest_command\",command:\"a\\tb\\u007f\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"T\",action:{label:\"go\",action:{type:\"minecraft:dynamic/run_command\",template:\"say $(name) $ $(other_1)\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"T\",action:{label:\"go\",action:{type:\"minecraft:dynamic/run_command\",template:\"say hi $\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"T\",action:{label:\"go\",action:{type:\"minecraft:dynamic/run_command\",template:\"say $(na me)\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"T\",action:{label:\"go\",action:{type:\"minecraft:dynamic/run_command\",template:\"say $(name\"}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"B\",pause:1b,after_action:\"close\",action:{label:\"ok\",width:1b}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"B\",pause:0b,can_close_with_escape:5,action:{label:\"ok\",width:2s}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"B\",pause:0.0f,can_close_with_escape:0.5d,action:{label:\"ok\",width:3.9f}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"B\",body:{type:\"minecraft:item\",item:{id:\"minecraft:stone\",count:1b},show_tooltip:0b,width:1b}}",
    "dialog show @s {type:\"minecraft:multi_action\",title:\"B\",columns:1b,actions:[{label:\"a\",action:{type:\"minecraft:change_page\",page:1b}}]}",
    "dialog show @s {type:\"minecraft:notice\",title:\"B\",inputs:[{type:\"minecraft:boolean\",key:\"k\",label:\"l\",initial:1},{type:\"minecraft:number_range\",key:\"n\",label:\"l\",start:0b,end:1b,initial:1b}]}",
    "dialog show @s {type:\"minecraft:notice\",title:\"B\",action:{label:\"c\",action:{type:\"minecraft:custom\",id:\"a:b\",payload:{n:5,s:1s,b:1b,l:[1,2],f:0.5f}}}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"E\",action:{label:\"x\",width:\"wide\"}}",
    "dialog show @s {type:\"minecraft:notice\",title:\"E\",pause:\"yes\"}",
    "dialog show @s {type:\"minecraft:notice\"}",
    "dialog show @s {type:5b,title:\"E\"}",
    "dialog show @s {type:\"minecraft:notice\",title:\"E\",action:[1b]}",
    "dialog show @s {type:\"minecraft:notice\",title:\"E\",action:{label:\"x\",width:0b}}",
    "dialog show @s [1b,0b]",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let declined = configuration::select_known_packs_reply(&[]).expect("short");
    let scenarios = [
        Scenario {
            reaches_registries: true,
            ..Scenario::new("custom dialogs", vec![hello(JOINER)])
        },
        Scenario {
            reply_packs: false,
            reaches_registries: true,
            configuration: vec![Send::Packet(declined)],
            ..Scenario::new(
                "custom dialogs without the known packs",
                vec![hello(JOINER)],
            )
        },
    ];
    let mut failures = login::compare_scenarios(&scenarios, (vanilla, None), (ours, None));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "custom dialogs",
        &[(OPERATOR, shown)],
    ));
    failures
}

fn shown(session: &mut Session) {
    run(session, DIALOG_COMMANDS);
}
