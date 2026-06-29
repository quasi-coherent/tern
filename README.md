# tern

[![Build status](https://github.com/quasi-coherent/tern/actions/workflows/ci.yaml/badge.svg?branch=master)](https://github.com/quasi-coherent/tern/actions/workflows/ci.yaml)
[![Crates.io](https://img.shields.io/crates/v/tern)][tern-cratesio]
[![Documentation](https://docs.rs/tern/badge.svg)][tern-docsrs]

> Bilingual database migrations for MySQL, PostgreSQL, or SQLite.

## Overview

`tern` is a Rust framework for building applications to manage a set of database migrations. At a
high level it provides a few core features:

- A simple macro interface creating a migration app that compiles with the migration source into a
  single target.
- An API for supplying a custom "context" to build and apply migrations.
- The query defining a migration can be written in ordinary SQL or in Rust using the custom context.
- Utilities for testing migrations themselves, or for setting up other tests.

For more information, see the Rust documentation [here][tern-docsrs] or browse some
[examples](./examples).

Have a question or problem? Open a [discussion][disc] or [issue][iss]!

## ⚠ Breaking changes ⚠

The default branch is a major release candidate so it contains many breaking changes over the
previous release. See the [`3.1.x`] branch for the current, non-RC version of `tern`.

## A note on a noun

This project is called `tern`. Apparently, so are many other database migration projects.

I can only assume this means that the migratory [species][tern-wiki] has a larger portion of their
budget going to SEO services than other families of birds that are known for having extremely long
migratory patterns.

It's hard to find any that can measure up to the tern though. Recent studies establish that the
Arctic tern, for instance, covers a round-trip length of 70,000km each year, which makes me wonder
if they do anything but migrate.

## Contributing

Contributions in the form of PR, feature request, or bug report are all very much appreciated.

Enhancements, defects, or general issues of behavior (flaws, if you will) belong in an issue with
that label.

## Licence

This project is licensed under either of:

- MIT license ([LICENSE-MIT](./LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](./LICENSE-APACHE)).

[disc]: https://github.com/quasi-coherent/tern
[iss]: https://github.com/quasi-coherent/tern
[tern-cratesio]: https://crates.io/crates/tern
[tern-docsrs]: https://docs.rs/tern/latest/tern/
[tern-wiki]: https://en.wikipedia.org/wiki/Elegant_tern
[`3.1.x`]: https://github.com/quasi-coherent/tern/tree/v3.1.x
