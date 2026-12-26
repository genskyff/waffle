# waffle

<div align="center">
  <img src="https://github.com/genskyff/waffle/blob/generated/stats.svg#gh-dark-mode-only" />
  <img src="https://github.com/genskyff/waffle/blob/generated/stats.svg#gh-light-mode-only" />
  <img src="https://github.com/genskyff/waffle/blob/generated/langs.svg#gh-dark-mode-only" />
  <img src="https://github.com/genskyff/waffle/blob/generated/langs.svg#gh-light-mode-only" />
</div>

GitHub stats for a profile page, drawn as waffle charts: each square stands for a fixed amount. GitHub Actions generates the two images every week and on every push to `main`, then commits them to the `generated` branch. They follow GitHub's light and dark themes.

## What is counted

- **Contributions**: the yearly totals on your GitHub profile, for work anywhere on GitHub. The columns show the last five years.
- **Everything else**: only repositories you own and have committed to, including private ones but not forks.

If GitHub does not return all of the data, the run fails and the previous images stay in place.

## Setup

1. [Use this template](https://github.com/genskyff/waffle/generate) to create a public repository.
2. Create a [fine-grained personal access token](https://github.com/settings/personal-access-tokens/new?name=waffle&administration=read) for **All repositories**. The link selects the one permission to add, **Administration: Read-only**, which the view counts need. Once the token expires, runs fail until you replace it.
3. On your GitHub profile, turn on **Contribution settings** > **Private contributions**. Otherwise the token cannot count them.
4. Add the token to the repository as an Actions secret named `ACCESS_TOKEN`.
5. Run the **Generate Images** workflow.
6. Embed the images, as at the top of this file, replacing `genskyff/waffle` with your own username and repository name.

## Run locally

With the token in the `ACCESS_TOKEN` environment variable, this writes `stats.svg` and `langs.svg` to the current directory:

```shell
cargo run --release
```
