# Release preparation

From the repository root, bump versions with `sh scripts/prepare-release.sh <version>` on Linux or `scripts/prepare-release.ps1 -Version <version>` on Windows. Let the script update manifests and lockfiles. The requested version must exceed the highest `v<SemVer>` tag on `origin`, including when revising an untagged version.
