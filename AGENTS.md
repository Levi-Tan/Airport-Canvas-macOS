# Project Agent Guidelines

## CI / GitHub Actions Policy
- **Do NOT run, wait for, watch, or rely on any CI / GitHub Actions tests** (such as `gh run watch`, polling workflow runs, or adding CI test steps). The user explicitly does not want CI testing because it wastes time.
- Focus on direct code implementation, local checks when available, and concise reporting.
