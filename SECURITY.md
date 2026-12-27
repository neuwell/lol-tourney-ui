# Security

## 脆弱性の報告 / Reporting a vulnerability

脆弱性を見つけたときは、公開の Issue ではなく、GitHub の
[Private vulnerability reporting](https://github.com/neuwell/lol-tourney-ui/security/advisories/new)
（リポジトリの Security タブ →「Report a vulnerability」）から知らせてください。

Please report vulnerabilities privately through GitHub's
[private vulnerability reporting](https://github.com/neuwell/lol-tourney-ui/security/advisories/new)
(Security tab → "Report a vulnerability"), not in a public issue.

## 対象 / Scope

- 最新のリリースだけを修正します。 / Only the latest release is fixed.
- アプリは配信 PC の中だけで動く前提です。ローカルサーバーは `127.0.0.1` でだけ待ち受けます。
  / The app is meant to run on the broadcast PC only; its local server listens on `127.0.0.1` only.
