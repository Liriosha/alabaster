use super::commands::run;
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETUP: &[&str] = &[
    "clear @s",
    r#"give @s shulker_box[container=[{slot:0,item:{id:"stone",count:5}},{slot:3,item:{id:"stone"}},{slot:4,item:{id:"diamond",count:2}}]]"#,
    r#"give @s bundle[bundle_contents=[{id:"apple",count:3},{id:"stick"}]]"#,
    r#"give @s firework_rocket[fireworks={flight_duration:2,explosions:[{shape:"star",has_trail:true},{shape:"burst"}]}]"#,
    r#"give @s writable_book[writable_book_content={pages:["one",{raw:"two",filtered:"2"}]}]"#,
    r#"give @s written_book[written_book_content={title:"Tale",author:"Ann",generation:1,pages:["first",{text:"second",bold:true}]}]"#,
    r#"give @s iron_sword[attribute_modifiers=[{type:"attack_damage",id:"a:b",amount:3.5,operation:"add_value",slot:"mainhand"},{type:"luck",id:"a:c",amount:1,operation:"add_multiplied_base"}]]"#,
    r#"give @s potion[potion_contents={potion:"minecraft:strong_swiftness",custom_effects:[{id:"glowing",amplifier:1,duration:200,ambient:true}]}]"#,
];

const COMMANDS: &[&str] = &[
    "clear @s *[container~{}] 0",
    r#"clear @s *[container~{items:{contains:[{items:"stone"}]}}] 0"#,
    r#"clear @s *[container~{items:{contains:[{items:"stone"},{items:"diamond",count:2}]}}] 0"#,
    r#"clear @s *[container~{items:{contains:[{items:"stone"},{items:"apple"}]}}] 0"#,
    r#"clear @s *[container~{items:{count:[{test:{items:"stone"},count:2}]}}] 0"#,
    r#"clear @s *[container~{items:{count:[{test:{items:"stone"},count:{min:3}}]}}] 0"#,
    "clear @s *[container~{items:{size:3}}] 0",
    "clear @s *[container~{items:{size:{max:2}}}] 0",
    r#"clear @s *[bundle_contents~{items:{contains:[{items:"apple",count:{min:2}}],size:2}}] 0"#,
    r#"clear @s *[bundle_contents~{items:{contains:[{items:"stone"}]}}] 0"#,
    r#"clear @s *[fireworks~{flight_duration:2,explosions:{contains:[{shape:"star",has_trail:true}]}}] 0"#,
    r#"clear @s *[fireworks~{explosions:{count:[{test:{has_trail:false},count:1}]}}] 0"#,
    "clear @s *[fireworks~{flight_duration:{min:3}}] 0",
    r#"clear @s *[writable_book_content~{pages:{contains:["two"]}}] 0"#,
    r#"clear @s *[writable_book_content~{pages:{contains:["2"]}}] 0"#,
    r#"clear @s *[written_book_content~{author:"Ann",title:"Tale",generation:1}] 0"#,
    r#"clear @s *[written_book_content~{pages:{contains:["first",{text:"second",bold:true}]}}] 0"#,
    r#"clear @s *[written_book_content~{pages:{contains:[{text:"second"}]}}] 0"#,
    "clear @s *[written_book_content~{resolved:true}] 0",
    r#"clear @s *[attribute_modifiers~{modifiers:{contains:[{attribute:"attack_damage",amount:{min:3,max:4},slot:"mainhand"}]}}] 0"#,
    r#"clear @s *[attribute_modifiers~{modifiers:{contains:[{id:"a:c",operation:"add_multiplied_base",slot:"any"}],size:2}}] 0"#,
    r#"clear @s *[attribute_modifiers~{modifiers:{contains:[{amount:{min:2,max:1}}]}}] 0"#,
    r#"clear @s *[potion_contents~{effects:{contains:[{"minecraft:speed":{amplifier:1}}]}}] 0"#,
    r#"clear @s *[potion_contents~{effects:{contains:[{"minecraft:glowing":{ambient:true,duration:{min:100}}}],size:2}}] 0"#,
    r#"clear @s *[potion_contents~{potions:"minecraft:swiftness",effects:{size:2}}] 0"#,
    r#"clear @s *[potion_contents~{effects:{count:[{test:{"minecraft:glowing":{visible:false}},count:1}]}}] 0"#,
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "item collections",
        &[(OPERATOR, checking)],
    )
}

fn checking(session: &mut Session) {
    run(session, SETUP);
    run(session, COMMANDS);
}
