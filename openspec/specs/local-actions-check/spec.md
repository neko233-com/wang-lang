# local-actions-check Specification

## Purpose
Inspect GitHub workflows without dispatching them and keep release notes available during development.

## Requirements

### Requirement: Offline workflow validation
The CLI SHALL validate the workflow job dependency graph and step forms offline without dispatching jobs or executing YAML commands.

#### Scenario: A repository with reusable jobs
- **WHEN** a workflow contains a valid job and a reusable workflow job depending on it
- **THEN** the checker reports both jobs and executes neither

#### Scenario: Invalid dependencies
- **WHEN** a dependency is missing or cyclic, or a step combines run and uses
- **THEN** the command exits unsuccessfully

### Requirement: Explicit Kiri verification
The CLI MUST require explicit selection before launching the repository's Kiri gate.

#### Scenario: Kiri unavailable
- **WHEN** the caller selects Kiri and its local process fails
- **THEN** the command fails without starting a hosted job

### Requirement: Release note validation
The CLI MUST ignore a leading unreleased development section without accepting an undated release.

#### Scenario: Changelog before a release
- **WHEN** an Unreleased heading and draft entries precede a dated release
- **THEN** changelog output contains only published notes

#### Scenario: Missing release date
- **WHEN** a numeric version has no date
- **THEN** changelog parsing fails
