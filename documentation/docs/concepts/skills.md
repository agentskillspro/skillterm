# Skills Format

Skillterm skills are Claude-compatible Markdown files: YAML frontmatter for metadata, Markdown body for content.

## Minimal example

```yaml
---
name: kubectl
description: |
  Kubernetes CLI for cluster management. Use for pods, deployments,
  services, debugging. Triggers on: kubectl, k8s, kubernetes.
---

## Overview

kubectl is the command-line tool for Kubernetes cluster management.

## Common Operations

### View Resources

kubectl get pods                 # List pods
kubectl get pods -A              # All namespaces
kubectl describe pod <name>      # Details

### Debugging

kubectl logs <pod> -f            # Follow logs
kubectl exec -it <pod> -- sh     # Shell in
```

## Metadata fields

The generator captures version-tracking metadata in addition to `name` and `description`:

| Field          | Purpose                                              |
|----------------|------------------------------------------------------|
| `name`         | Skill identifier; matches the command or service     |
| `description`  | Trigger context; used for routing and assist prompts |
| `tool-version` | CLI version captured from `--version` (e.g. `8.5.0`) |
| `api-version`  | API version for SaaS (e.g. `2024-12-01`)             |
| `generated`    | Date the skill was created                           |

## Scope rules

Every skill must map to exactly one of:

1. A specific CLI tool (`curl`, `git`, `kubectl`, `docker`)
2. A specific SaaS / website CLI (`aws-s3`, `stripe`, `gh`, `vercel`)

### Valid

```
curl          - CLI tool
git           - CLI tool
kubectl       - CLI tool (Kubernetes)
docker        - CLI tool
aws-s3        - SaaS (AWS S3 service)
aws-ec2       - SaaS (AWS EC2 service)
stripe        - SaaS (Stripe CLI)
gh            - SaaS (GitHub CLI)
vercel        - SaaS (Vercel CLI)
```

### Invalid (too broad)

```
cloud-tools   - multiple services
devops        - category, not a tool
networking    - multiple tools
aws           - should be aws-s3, aws-ec2, etc.
```

### Naming convention

| Type                  | Pattern               | Examples                   |
|-----------------------|-----------------------|----------------------------|
| CLI tool              | `<command>`           | `curl`, `git`, `jq`        |
| SaaS with subcommands | `<cli>-<subcommand>`  | `aws-s3`, `gcloud-run`     |
| SaaS single CLI       | `<service>`           | `stripe`, `vercel`         |

## Multi-file skills

Generated skills typically live in `~/.skillterm/skills/<name>/` with `SKILL.md` as the entry point plus optional `references/*.md` files for long-form content (API reference, advanced examples, etc.).

For SaaS skills, the generator adds dedicated sections for Quick Start, Authentication, API Integration, and Environment Variables.
