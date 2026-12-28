## ADDED Requirements

### Requirement: Windows native subprocess switches
Windows native os.exec MUST deliver standalone slash-letter switches without wrapping those switches in double quotes. It MUST preserve CRT quoting for image paths and arguments containing whitespace, backslashes or quotes.

#### Scenario: Process exit and redirected output
- **WHEN** a caller explicitly executes cmd with /C or /D and /c
- **THEN** the actual exit status and separate stdout and stderr are returned

#### Scenario: Empty and quoted arguments
- **WHEN** a child receives an empty string, spaces, a literal quote and a trailing backslash
- **THEN** the original arguments reach the program without extra delimiters

#### Scenario: Missing executable
- **WHEN** the requested program cannot be started
- **THEN** the result has code -1 and a diagnostic
