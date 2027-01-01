use std::{net::SocketAddr, path::PathBuf};

use sf_protocol::wire::WEB_PAGE_PORT;

const DEFAULT_DIST: &str = "web/dist";

pub(crate) struct Options {
    pub(crate) listen: SocketAddr,
    pub(crate) dist: PathBuf,
    pub(crate) root: PathBuf,
    pub(crate) build: bool,
    pub(crate) watch: bool,
}

impl Options {
    pub(crate) fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            listen: SocketAddr::from(([127, 0, 0, 1], WEB_PAGE_PORT)),
            dist: PathBuf::from(DEFAULT_DIST),
            root: PathBuf::from("."),
            build: false,
            watch: false,
        };
        let mut values = arguments.iter();
        while let Some(argument) = values.next() {
            match argument.as_str() {
                "--build" => options.build = true,
                "--watch" => options.watch = true,
                "--host" => {
                    // Vite と同じく、指定なしで全インターフェースを待ち受ける。
                    options.listen = SocketAddr::from(([0, 0, 0, 0], options.listen.port()));
                }
                "--listen" => {
                    let value = values.next().ok_or("--listen に値がありません")?;
                    options.listen = value
                        .parse()
                        .map_err(|error| format!("invalid listen: {error}"))?;
                }
                "--dist" => {
                    options.dist = PathBuf::from(values.next().ok_or("--dist に値がありません")?);
                }
                "--root" => {
                    options.root = PathBuf::from(values.next().ok_or("--root に値がありません")?);
                }
                "--help" => return Err(usage()),
                other => return Err(format!("unknown option: {other}")),
            }
        }
        Ok(options)
    }
}

fn usage() -> String {
    "usage: snowfairy-web [--build] [--watch] [--host] [--listen <addr>] [--dist <directory>] [--root <directory>]"
        .to_owned()
}
