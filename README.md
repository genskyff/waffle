# waffle

GitHub stats for a profile page, in a choice of designs. GitHub Actions generates the two images every week and on every push to `main`, then commits them to the `generated` branch. They follow GitHub's light and dark themes.

## Templates

Each template draws two images, `stats.svg` and `langs.svg`. The ones below show made-up data.

### `A`

A square for each week, in the color of its main language, and one for each quarter in each language.

<div align="center">
  <img src="assets/A-stats.svg#gh-dark-mode-only" alt="stats.svg with template A" />
  <img src="assets/A-stats.svg#gh-light-mode-only" alt="stats.svg with template A" />
  <img src="assets/A-langs.svg#gh-dark-mode-only" alt="langs.svg with template A" />
  <img src="assets/A-langs.svg#gh-light-mode-only" alt="langs.svg with template A" />
</div>

### `B`

Ridges for the hours of the day, from Monday to Sunday, and for the commits in each language by month.

<div align="center">
  <img src="assets/B-stats.svg#gh-dark-mode-only" alt="stats.svg with template B" />
  <img src="assets/B-stats.svg#gh-light-mode-only" alt="stats.svg with template B" />
  <img src="assets/B-langs.svg#gh-dark-mode-only" alt="langs.svg with template B" />
  <img src="assets/B-langs.svg#gh-light-mode-only" alt="langs.svg with template B" />
</div>

### `C`

Half-circles for the lines added and deleted each month, and half-rings for the size of the code in each language.

<div align="center">
  <img src="assets/C-stats.svg#gh-dark-mode-only" alt="stats.svg with template C" />
  <img src="assets/C-stats.svg#gh-light-mode-only" alt="stats.svg with template C" />
  <img src="assets/C-langs.svg#gh-dark-mode-only" alt="langs.svg with template C" />
  <img src="assets/C-langs.svg#gh-light-mode-only" alt="langs.svg with template C" />
</div>

### `D`

A city with a building for each month, and a tile for each percent of the code, as high as its commits.

<div align="center">
  <img src="assets/D-stats.svg#gh-dark-mode-only" alt="stats.svg with template D" />
  <img src="assets/D-stats.svg#gh-light-mode-only" alt="stats.svg with template D" />
  <img src="assets/D-langs.svg#gh-dark-mode-only" alt="langs.svg with template D" />
  <img src="assets/D-langs.svg#gh-light-mode-only" alt="langs.svg with template D" />
</div>

### `E`

A report on the last full week, and on how the last 90 days compare with all time.

<div align="center">
  <img src="assets/E-stats.svg#gh-dark-mode-only" alt="stats.svg with template E" />
  <img src="assets/E-stats.svg#gh-light-mode-only" alt="stats.svg with template E" />
  <img src="assets/E-langs.svg#gh-dark-mode-only" alt="langs.svg with template E" />
  <img src="assets/E-langs.svg#gh-light-mode-only" alt="langs.svg with template E" />
</div>

### `G`

A spiral with a turn for each year and a bar for each week, and a rose with a petal for each month.

<div align="center">
  <img src="assets/G-stats.svg#gh-dark-mode-only" alt="stats.svg with template G" />
  <img src="assets/G-stats.svg#gh-light-mode-only" alt="stats.svg with template G" />
  <img src="assets/G-langs.svg#gh-dark-mode-only" alt="langs.svg with template G" />
  <img src="assets/G-langs.svg#gh-light-mode-only" alt="langs.svg with template G" />
</div>

## Choose a template

Set a repository variable. The code stays as it is:

1. Go to **Settings** > **Secrets and variables** > **Actions** > **Variables** and add a variable named `TEMPLATE` with the name as its value, such as `B`.
2. Run the **Generate Images** workflow.

If the variable is missing, empty or not the name of a template, the images use `A`.

## Add a template

Each template is a [Jinja](https://docs.rs/minijinja/latest/minijinja/syntax/) file in [`templates`](templates), named after the value that selects it. To add one, copy a file there and change it:

- The blocks `stats` and `langs` draw the two images.
- [`src/stats.rs`](src/stats.rs) lists the data to draw, as the fields of `Stats`.
- [`src/template.rs`](src/template.rs) has the filters that come on top of Jinja's own: `digits`, `compact`, `nice` and `smooth`.
- [`templates/shared/card.jinja`](templates/shared/card.jinja) has the frame that makes an image follow the theme.

To look at the result, run `cargo run -- examples`. It needs no token: it draws every template with the made-up data in [`assets/example.json`](assets/example.json) and writes the images to [`assets`](assets), where this README gets them from. A new template also needs its own section under [Templates](#templates).

`cargo test` checks that every template draws valid images.

## What is counted

The images cover only repositories you own and have committed to, including private ones but not forks. Weeks start on Sunday, in UTC.

- **Commits by language**: estimates, because GitHub does not tell which language a commit is in. The commits to a repository are split over its languages by the size they have today. Repositories with less than 1,000 bytes of code count towards no language.
- **Hours of the day** (template `B`): the commits of everyone in these repositories, each in its own time zone.

Every run collects the data for all templates. If GitHub does not return all of it, the run fails and the previous images stay in place.

## Setup

1. [Use this template](https://github.com/genskyff/waffle/generate) to create a public repository.
2. Create a [fine-grained personal access token](https://github.com/settings/personal-access-tokens/new?name=waffle&administration=read) for **All repositories**. The link selects the one permission to add, **Administration: Read-only**, which the view counts need. Once the token expires, runs fail until you replace it.
3. Add the token to the repository as an Actions secret named `ACCESS_TOKEN`.
4. Run the **Generate Images** workflow.
5. Embed the images in your profile README, replacing `OWNER/REPO` with your own username and repository name:

   ```html
   <div align="center">
     <img src="https://github.com/OWNER/REPO/blob/generated/stats.svg#gh-dark-mode-only" />
     <img src="https://github.com/OWNER/REPO/blob/generated/stats.svg#gh-light-mode-only" />
     <img src="https://github.com/OWNER/REPO/blob/generated/langs.svg#gh-dark-mode-only" />
     <img src="https://github.com/OWNER/REPO/blob/generated/langs.svg#gh-light-mode-only" />
   </div>
   ```

## Run locally

With the token in the `ACCESS_TOKEN` environment variable, and the name of a template in `TEMPLATE` if you want another one than `A`, run this in the root of the repository. It writes `stats.svg` and `langs.svg` there:

```shell
cargo run --release
```
