# bolt

Thunderstorm in the terminal.

![bolt demo](assets/demo.gif)

Truecolor terminal required (Ghostty, Kitty, Alacritty, WezTerm).

## Run

One command (needs [Rust](https://rustup.rs/)):

```bash
cargo install --git https://github.com/FedorRust/bolt && bolt
```

After that, just:

```bash
bolt
```

Colors (set at launch, then restart to change):

```bash
bolt -c gold
bolt --color ice
```

`blue` (default), `gold`, `violet`, `green`, `red`, `cyan`, `orange`, `ice`.

Quit with `q` or `Esc`.

## From source

```bash
git clone https://github.com/FedorRust/bolt.git
cd bolt
cargo install --path .
bolt
```

## License

MIT. See [LICENSE](LICENSE).
