# Code signing policy

**Beta 1 is unsigned.** No certificate or sponsorship has been granted. Use the [official release](https://github.com/Wisemind-Projects/coolersync/releases/tag/v1.0.0-beta.1) and compare the installer with its SHA-256 checksum.

[Windows builds](https://github.com/Wisemind-Projects/coolersync/actions/workflows/build.yml) · [Beta 1 source](https://github.com/Wisemind-Projects/coolersync/tree/v1.0.0-beta.1)

## Responsibilities

| Role | Maintainers | Responsibility |
| --- | --- | --- |
| Authors | [@lunpessoa](https://github.com/lunpessoa) | Maintain source and build definitions |
| Reviewers | [@lunpessoa](https://github.com/lunpessoa) | Review changes from outside contributors before merging |
| Approvers | [Wisemind Projects owners](https://github.com/orgs/Wisemind-Projects/people?query=role%3Aowner), initially [@lunpessoa](https://github.com/lunpessoa) | Inspect the exact commit, verified build and requested files before manually approving each signature |

Maintainers must use multi-factor authentication for both GitHub and SignPath. Reviewers must investigate suspected violations and report compromised credentials or artifacts. See [Security](../SECURITY.md) and [Privacy](PRIVACY.md). CoolerSync keeps readings on the local computer and attached display. The dashboard does not send user data to network services.

## Signing scope

Only the first-party dashboard, launcher and Inno Setup installer are eligible for a signing request. The optional upstream PawnIO download keeps its original signature. Third-party DLLs, the driver, user logs, diagnostic executables and arbitrary uploads are excluded. Sign only artifacts built from this repository's reviewed main branch on GitHub-hosted Windows runners.

[The signing workflow](../.github/workflows/sign.yml) is manually dispatched and disabled by default. It submits the two first-party executables as one artifact. After approval, it verifies their Authenticode signatures and packages them. The installer requires a second approval. The workflow validates the returned signature before uploading the final artifact. Publishing a release is a separate manual step.

## Activation after acceptance

1. Confirm project eligibility, maintainer roles, MFA and the current [Foundation terms](https://signpath.org/terms). Install the SignPath GitHub integration only for this repository and configure the trusted GitHub build origin.
2. Restrict the signing policy to this repository, approved workflow and main branch with manual approval for each request. Review [the app configuration](../signpath/app.xml) and [installer configuration](../signpath/installer.xml) in SignPath. Enforce the exact product name, product version and paths. Update all versions together before a release.
3. Restrict the GitHub **signing** environment to the main branch. Configure the environment secret `SIGNPATH_API_TOKEN` with submitter rights only. Add `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_POLICY_SLUG`, `SIGNPATH_APP_CONFIG` and `SIGNPATH_INSTALLER_CONFIG` as variables. Never commit credentials.
4. Set the repository variable `SIGNPATH_ENABLED` to `true` only after the account, environment and policy are ready. Verify the provider and timestamps on the result before publishing. Never overwrite a published unsigned release with a differently signed binary.

References: [GitHub integration](https://docs.signpath.io/trusted-build-systems/github) and [artifact configuration](https://docs.signpath.io/artifact-configuration/reference).
