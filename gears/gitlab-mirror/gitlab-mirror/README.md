# GitLab Mirror

The `gitlab-mirror` gear will keep a local copy of GitLab project data (issues, merge requests, discussions, pipelines)
and serve it through a GitLab-shaped REST API, so that readers do not use up GitLab's rate limits.

This is the start of the gear: it starts and stops with the server, it has two routes, and its migration creates the
tables `gitlab_mirror__connections`, `gitlab_mirror__projects`, `gitlab_mirror__issues`,
`gitlab_mirror__merge_requests` and `gitlab_mirror__notes`. No route uses them yet, and the gear does not read from
GitLab. What it will do is described in the [PRD](../docs/PRD.md) and the [DESIGN](../docs/DESIGN.md).

| Route | Login | Answer |
|---|---|---|
| `GET /gitlab-mirror/v1/health` | no | Name and version of the gear |
| `GET /gitlab-mirror/v1/connections/{connection}` | yes | `404`, until the route reads the table |

## Settings

| Setting | Default | What it does |
|---|---|---|
| `rest.enabled` | `true` | `false` turns off all routes of the gear |

## Run it

Run the server from the root of the repository:

```bash
cargo run --bin cf-gears-example-server --no-default-features --features gitlab-mirror,static-tenants,static-authn,static-authz,account-management,static-idp,model-registry -- --config config/e2e-local.yaml run
```

The server keeps this terminal busy, so send the request from a second one:

```bash
curl http://127.0.0.1:8086/gitlab-mirror/v1/health
```
