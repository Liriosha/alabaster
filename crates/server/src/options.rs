use std::path::PathBuf;

const FLAGS: [&str; 10] = [
    "nogui",
    "initSettings",
    "demo",
    "bonusChest",
    "forceUpgrade",
    "eraseCache",
    "recreateRegionFiles",
    "safeMode",
    "help",
    "jfrProfile",
];
const VALUED: [&str; 5] = ["universe", "world", "port", "serverId", "pidFile"];
pub const HELP: &str = concat!(
    "Option                 Description                                         \n",
    "------                 -----------                                         \n",
    "--bonusChest                                                               \n",
    "--demo                                                                     \n",
    "--eraseCache                                                               \n",
    "--forceUpgrade                                                             \n",
    "--help                                                                     \n",
    "--initSettings         Initializes 'server.properties' and 'eula.txt', then\n",
    "                         quits                                             \n",
    "--jfrProfile                                                               \n",
    "--nogui                                                                    \n",
    "--pidFile <Path>                                                           \n",
    "--port <Integer>       (default: -1)                                       \n",
    "--recreateRegionFiles                                                      \n",
    "--safeMode             Loads level with vanilla datapack only              \n",
    "--serverId <String>                                                        \n",
    "--universe <String>    (default: .)                                        \n",
    "--world <String>                                                           \n",
);
const DEFAULT_UNIVERSE: &str = ".";
const NO_PORT: i32 = -1;
pub const NOGUI: &str = "nogui";

pub struct Spec {
    flags: &'static [&'static str],
    valued: &'static [&'static str],
    lenient: bool,
}

impl Spec {
    pub const fn new(
        flags: &'static [&'static str],
        valued: &'static [&'static str],
        lenient: bool,
    ) -> Spec {
        Spec {
            flags,
            valued,
            lenient,
        }
    }
}

pub const SERVER: Spec = Spec::new(&FLAGS, &VALUED, false);

#[derive(Default)]
pub struct Options {
    flags: Vec<&'static str>,
    values: Vec<(&'static str, String)>,
    non_options: Vec<String>,
}

impl Options {
    pub fn parse(spec: &Spec, args: impl IntoIterator<Item = String>) -> Result<Options, String> {
        let mut options = Options::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                options.non_options.extend(args.by_ref());
                break;
            }
            let Some(body) = arg
                .strip_prefix("--")
                .or_else(|| arg.strip_prefix('-').filter(|body| !body.is_empty()))
            else {
                options.non_options.push(arg);
                continue;
            };
            let (name, inline) = match body.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (body, None),
            };
            let resolved = match resolve(spec, name) {
                Ok(resolved) => resolved,
                Err(_) if spec.lenient => {
                    options.non_options.push(arg);
                    continue;
                }
                Err(error) => return Err(error),
            };
            match resolved {
                Resolved::Flag(flag) => options.flags.push(flag),
                Resolved::Valued(option) => {
                    let value = inline
                        .or_else(|| args.next())
                        .ok_or_else(|| format!("joptsimple.OptionMissingRequiredArgumentException: Option {option} requires an argument"))?;
                    options.values.push((option, value));
                }
            }
        }
        Ok(options)
    }

    pub fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
            || (flag == NOGUI && self.non_options.iter().any(|arg| arg == NOGUI))
    }

    pub fn value(&self, option: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(name, _)| *name == option)
            .map(|(_, value)| value.as_str())
    }

    pub fn universe(&self) -> PathBuf {
        PathBuf::from(self.value("universe").unwrap_or(DEFAULT_UNIVERSE))
    }

    pub fn world(&self) -> Option<&str> {
        self.value("world")
    }

    pub fn port(&self) -> Result<i32, String> {
        self.value("port").map_or(Ok(NO_PORT), |text| {
            text.parse().map_err(|_| {
                let cause = format!("java.lang.NumberFormatException: For input string: \"{text}\"");
                format!(
                    "joptsimple.OptionArgumentConversionException: Cannot parse argument '{text}' of option port
Caused by: joptsimple.internal.ReflectionException: {cause}
Caused by: {cause}"
                )
            })
        })
    }

    pub fn pid_file(&self) -> Option<PathBuf> {
        self.value("pidFile").map(PathBuf::from)
    }
}

enum Resolved {
    Flag(&'static str),
    Valued(&'static str),
}

fn resolve(spec: &Spec, name: &str) -> Result<Resolved, String> {
    if let Some(flag) = spec.flags.iter().find(|candidate| **candidate == name) {
        return Ok(Resolved::Flag(flag));
    }
    if let Some(option) = spec.valued.iter().find(|candidate| **candidate == name) {
        return Ok(Resolved::Valued(option));
    }
    let mut flags = spec.flags.iter().filter(|flag| flag.starts_with(name));
    let mut valued = spec.valued.iter().filter(|option| option.starts_with(name));
    match (flags.next(), valued.next(), flags.next(), valued.next()) {
        (Some(flag), None, None, None) if !name.is_empty() => Ok(Resolved::Flag(flag)),
        (None, Some(option), None, None) if !name.is_empty() => Ok(Resolved::Valued(option)),
        _ => Err(format!(
            "joptsimple.UnrecognizedOptionException: {name} is not a recognized option"
        )),
    }
}
