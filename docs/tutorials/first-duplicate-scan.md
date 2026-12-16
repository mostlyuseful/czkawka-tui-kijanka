# Review a duplicate without deleting anything

Start with [Kijanka on your PATH](../how-to/install.md) in a Linux terminal at least 80 columns wide and 24 lines tall. Use the same shell throughout. We'll make three six-byte files and find the two with identical contents.

## Make a practice directory

```sh
demo=$(mktemp -d) || exit 1
mkdir "$demo/files"
printf 'hello\n' > "$demo/files/one.txt"
cp "$demo/files/one.txt" "$demo/files/two.txt"
printf 'other\n' > "$demo/files/control.txt"
sha256sum "$demo"/files/*.txt > "$demo/before"
```

Start in full-hash mode with private settings and caches so your usual scan roots and filters cannot affect this exercise:

```sh
XDG_CONFIG_HOME="$demo/config" XDG_CACHE_HOME="$demo/cache" XDG_DATA_HOME="$demo/data" \
  kijanka --protocol text --tool hash "$demo/files"
```

## Find the pair

1. Press **s**. In *Scan preflight*, check that only your practice directory is included. Press **Enter**.
2. Wait for **Scan complete · 1 group**. Look for **2 copies**, `one.txt` and `two.txt`. The control has the same size, but different contents, so it isn't listed.
3. Highlight `two.txt` with the arrows. Press **Space**, then **d**. Read the path in *Review file operations*. You have only made a plan.
4. **Press Esc, not Y.** Back in the results, press **q** to quit.

## Check the originals

```sh
sha256sum --check "$demo/before"
```

All three names should report **OK**. You have reviewed a real duplicate pair without changing a file. The temporary directory named by `$demo` contains only the practice files and this run's settings, checksums and caches.

[Back to Kijanka](../../README.md)
