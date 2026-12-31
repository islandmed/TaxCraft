<p align="center">
  <img src="docs/images/banner.png" width="880" alt="TaxCraft: free, private US and Canada tax software">
</p>

<p align="center">
  <strong>Work out your 2026 US or Canadian taxes without uploading your income to anyone.</strong><br/>
  Free, open source, no account.
</p>

<p align="center">
  <a href="https://taxcraft.app"><strong>Open TaxCraft in your browser</strong></a>
  &nbsp;|&nbsp; <a href="https://github.com/islandmed/TaxCraft/releases/latest"><strong>Download for Windows, Mac or Linux</strong></a>
  &nbsp;|&nbsp; <a href="https://github.com/islandmed/taxcraft-support">Get help</a>
  &nbsp;|&nbsp; <a href="PRIVACY.md">Privacy</a>
</p>

<p align="center">
  <img src="docs/images/screenshot.jpg" width="880" alt="TaxCraft with a sample return, showing the refund updating at the top">
</p>

> **TaxCraft gives you an estimate. E-File is coming in 2027.** For now you file the return yourself, and the last step
> shows you how, online or on paper. TaxCraft tells you when something on your return isn't covered or
> hasn't been checked. Always compare the result with your slips and the official IRS or CRA forms before you file.

## What it does

- **Asks only what applies to you**, then shows your refund or balance as you type.
- **Reads your slips** on your own device: T4, W-2, RL-1, T5, T5008 and RRSP receipts as PDFs.
- **Shows its work.** Click any line to see the formula, the numbers used and the form it comes from.
- **Answers "what if" questions**, such as how much to put in an RRSP to get a $5,000 refund.
- **Tracks investments** from brokerage CSV files, including US wash sales and Canadian superficial losses.
- **Shows you how to file**, with the due dates and links to the official forms and mailing addresses.
- **Saves privately**, with optional encryption, and exports a printable PDF.

## What's covered

| | Checked against official figures | Included, not checked yet |
| :--- | :--- | :--- |
| **Canada** | Federal tax and all provinces and territories except Quebec: employment income, dividends, spouse, age and pension credits | Quebec, self-employment, splitting income between provinces, corporations (T2) |
| **United States** | Federal Form 1040: jobs, self-employment, investments, Social Security and pensions, family, childcare, college and Earned Income credits, tips and overtime, and the extra taxes at high incomes. Main income tax for 45 states and DC, or no wage tax where there is none. Corporation tax (1120) and S-Corp pass-through (1120-S) | Idaho, Louisiana, Maryland, New Mexico and Utah income tax, state corporation taxes |
| **Both** | | US and Canada cross-border returns |

Not included: low-income tax reductions in Atlantic Canada, the Canada Workers Benefit,
pension splitting, disability credits, states' own credits, US city and county income taxes, and the US health insurance marketplace credit. The app warns you if one of these may affect you.

## Run it yourself

You need [Rust](https://rustup.rs) 1.85 or newer. To read photos and scans of slips in the desktop app, also
install `poppler` and `tesseract`.

```bash
git clone https://github.com/islandmed/TaxCraft.git
cd TaxCraft
cargo run --release -p tc-ui          # desktop app
cargo test --workspace                # tests
```

<details>
<summary><strong>Command line</strong></summary>

```bash
cargo run -p tc-cli -- calc examples/ca_bc_creator_2026.json
cargo run -p tc-cli -- explain examples/us_creator_2026.json 1040.line_16
cargo run -p tc-cli -- what-if examples/ca_bc_creator_2026.json --add-retirement 10000
cargo run -p tc-cli -- brokerage examples/brokerage_trades_2026.csv --country US
cargo run -p tc-cli -- export-pdf examples/ca_bc_creator_2026.json -o ca_2026.pdf
```
</details>

<details>
<summary><strong>AI assistants (MCP)</strong></summary>

Build the server with `cargo build --release -p tc-mcp`, then add it to your assistant. Anything you ask the assistant
to calculate goes to that assistant's provider.

```json
{ "mcpServers": { "taxcraft": { "command": "/path/to/TaxCraft/target/release/taxcraft-mcp" } } }
```
</details>

<details>
<summary><strong>Web app</strong></summary>

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.131
./web/build-web.sh                    # builds web/dist
python3 web/serve-https.py            # https://localhost:8443
```
</details>

## How the code is organised

| Folder | What's in it |
| :--- | :--- |
| `crates/tc-core` | Money, tax brackets and results |
| `crates/tc-rules` | The 2026 tax rules |
| `crates/tc-ingest` | Slip reading and brokerage files |
| `crates/tc-pdf` | PDF export |
| `crates/tc-ui` | The desktop and web app |
| `crates/tc-cli`, `crates/tc-mcp` | Command line tool and MCP server |
| `web` | The taxcraft.app site |

## Licence

Code is [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer. The TaxCraft name and logo are covered by
[LICENSE-BRAND.txt](LICENSE-BRAND.txt). TaxCraft isn't tax advice.
