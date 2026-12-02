# laravel-rust-api

A small JSON API built with [Laravel for Rust](https://laravel.com/rust/docs). It's the Rust side of a benchmark
against the same API written in Laravel PHP (PHP-FPM + nginx, and Octane + FrankenPHP). The benchmark harness, the
PHP app, the deployment configs and the raw results are in the companion repository
**[octane-fpm-rust-bench](https://github.com/RebinMA/octane-fpm-rust-bench)**.

The code is deliberately ordinary framework code: a `#[model]`, typed `Query<T>` and `Valid<T>` input, `create!`, and
the framework's default middleware, pool sizes and runtime. There is no hand-tuning.

## Endpoints

| Endpoint | Behaviour |
|---|---|
| `GET /api/hello` | `{"message": "Hello, world!"}` |
| `GET /api/products?category=books` | The first 20 products in the category, ordered by `id`, as a bare JSON array. `422` if `category` is missing or not one of `electronics, books, clothing, home, sports, toys, food, health`. |
| `POST /api/products` | Validates `name` (required, ≤255), `sku` (required, ≤64, not unique), `price` (required, numeric, ≥0), `stock` (required, integer, ≥0), `category` (required, one of the 8) and `description` (optional, ≤2000). Returns `201` with the created product, or Laravel's standard `422` JSON. |

A product serializes with exactly `id, name, sku, price, stock, category, description, created_at, updated_at`:

```json
{"id":1,"name":"Id sed voluptatum","sku":"ELW-46414","price":"194.31","stock":525,"category":"books","description":"Et ratione libero totam nisi. ...","created_at":"2025-01-01T00:00:00.000000Z","updated_at":"2025-01-01T00:00:00.000000Z"}
```

## Where the code is

| File | What it holds |
|---|---|
| [src/models/product.rs](src/models/product.rs) | `Product` model, `Category` enum, factory |
| [src/http/handlers/products.rs](src/http/handlers/products.rs) | `index` (query filter) and `store` (validated input) |
| [src/routes/api.rs](src/routes/api.rs) | `/api/hello` and the product routes |
| [database/migrations/2026_12_02_000000_create_products_table.rs](database/migrations/2026_12_02_000000_create_products_table.rs) | The `products` table, used by the test database |
| [tests/products.rs](tests/products.rs) | Feature tests: success, validation failures and the response shape |

## Running it

```sh
cp .env.example .env         # point DATABASE_URL at a MySQL database
laravel migrate
laravel serve                # http://127.0.0.1:8000
cargo test                   # feature tests, each on an isolated copy of the database
```

In the benchmark, the app doesn't migrate or seed its own database. It reads and writes the `bench` database that
the PHP app creates and seeds (`php artisan migrate:fresh --seed`), so both apps serve byte-identical data.

### How the benchmark builds and runs it

```sh
cargo build --release      # Cargo's standard release profile; clean build took 52.2 s on an M5 Pro

set -a; . ../octane-fpm-rust-bench/deploy/rust/bench.env; set +a
APP_URL=http://127.0.0.1:8000 SERVER_HOST=127.0.0.1 SERVER_PORT=8000 \
    ./target/release/laravel-rust-api
# second mode: the same, plus DB_MAX_CONNECTIONS=100
```

- **Production environment:** `APP_ENV=production`, `APP_DEBUG=false`, `LOG_LEVEL=error`, in-memory cache and
  session, and the `bench` database over the Unix socket `/tmp/mysql.sock`, the same as the PHP app. The server
  prints one startup line and logs nothing per request.
- **`APP_URL=http://127.0.0.1:<port>`:** in production the framework only answers requests for `APP_URL`'s host
  and returns `400` for any other.
- **The binary is the whole deployment** (57 MB). Run from an empty directory with only environment variables, it
  serves every endpoint and needs no other files.
- **Database pool:** the framework default is **10** connections (`max_connections: 10` in `ConnectionConfig`,
  in `laravel-rust-core`'s `src/config/database.rs`, overridable with `DB_MAX_CONNECTIONS`). The benchmark runs
  both the default and `DB_MAX_CONNECTIONS=100`. Everything else is the framework default, including one Tokio
  worker thread per core.

## Results

Apple M5 Pro (15 cores), 48 GB RAM, macOS 27.2, MySQL 8.4. Requests per second, median of 3 × 30 s runs with
[oha](https://github.com/hatoo/oha). Every run got the expected status for 100% of requests, and all three modes
ran with the same final configuration. Expect roughly ±10–15% variation between sessions on the same machine.

| Endpoint | Concurrency | PHP-FPM + nginx | Octane + FrankenPHP | Rust (pool 10) | Rust (pool 100) |
|---|---:|---:|---:|---:|---:|
| `GET /api/hello` | 10 | 9,888 | 18,572 | **84,440** | **85,036** |
| `GET /api/hello` | 50 | 12,898 | 24,480 | **148,682** | **147,827** |
| `GET /api/hello` | 100 | 13,357 | 25,065 | **156,020** | **154,611** |
| `GET /api/products?category=books` | 10 | 3,544 | 5,104 | **31,583** | **33,587** |
| `GET /api/products?category=books` | 50 | 4,423 | 5,837 | **29,936** | **29,557** |
| `GET /api/products?category=books` | 100 | 4,389 | 5,820 | **30,073** | **29,167** |
| `POST /api/products` | 10 | 3,962 | 7,213 | **13,157** | **18,512** |
| `POST /api/products` | 50 | 5,412 | 7,918 | **15,142** | **21,610** |
| `POST /api/products` | 100 | 5,324 | 8,033 | **16,151** | **22,720** |

| | PHP-FPM + nginx | Octane + FrankenPHP | Rust (pool 10) | Rust (pool 100) |
|---|---:|---:|---:|---:|
| Peak memory | 640–804 MB | 185–264 MB | **32–82 MB** | **32–75 MB** |
| Startup (single measurement) | 161 ms | 412 ms | 629 ms | 890 ms |
| Deploy size | 268 MB | 268 MB | **57 MB** (binary only) | **57 MB** |

The larger pool lifts `POST` throughput by 41–43% and cuts its p99 latency at 100 connections from 54 ms to
21 ms. It makes no real difference to the read endpoints.

Latency, memory for each run and the methodology are in
[octane-fpm-rust-bench](https://github.com/RebinMA/octane-fpm-rust-bench).

## Parity notes

Matching the PHP app's output exactly took a few deliberate choices:

- **Timestamps** are serialized in Laravel PHP's format (`2025-01-01T00:00:00.000000Z`) with a small
  `serialize_with` function on the model. The framework's default is RFC 3339 without fractions.
- **A missing or unknown `category`** returns `422` through `invalid!`. A required `Query<T>` field would return
  `400` instead. The one remaining difference from PHP is that a *missing* category says "The selected category is
  invalid." where PHP says "The category field is required."
- **Unsigned columns.** The PHP migration creates `id` as `BIGINT UNSIGNED` and `stock` as `INT UNSIGNED`. sqlx only
  decodes unsigned columns into unsigned Rust types, so the model uses `u64` and `u32`.
- **Time zone.** sqlx always sets the MySQL session to `+00:00`. The PHP app sets the same (`DB_TIMEZONE`), so both
  read the seeded `TIMESTAMP` values as the same instant even though the MySQL server runs in local time.

