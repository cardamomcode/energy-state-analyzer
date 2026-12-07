// # EsaignoreTests
//
// This suite exercises `.esaignore` pattern matching; each case states whether a path under the project
// root is excluded. Tests are registered by Main.fs. Matching is pure path arithmetic, so cases use
// synthetic absolute paths rather than files on disk.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.EsaignoreTests

open Scriptorium.Quill
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test
open Energy.Core.Paths
open Energy.Core.Esaignore

/// Root used by every case; paths below it stand in for scanned files.
let private root = "/project"

/// Report whether `relative`, resolved under the synthetic root, is excluded by the given patterns.
let private ignored (patterns: string list) (relative: string) =
    isIgnored (Path(root + "/" + relative)) (Path root) patterns

/// One pattern, one path below the root, and whether that path should be excluded.
type private IgnoreCase =
    {
        Name: string
        Pattern: string
        Relative: string
        Expected: bool
    }

/// Pattern shapes and boundaries the matcher must classify, including the leading-star and repeated-suffix
/// cases that the earlier position-tracking matcher got wrong.
let private cases =
    [
        {
            Name = "leading star matches a basename by suffix"
            Pattern = "*.stories.tsx"
            Relative = "src/ui/card.stories.tsx"
            Expected = true
        }
        {
            Name = "leading star does not match a different suffix"
            Pattern = "*.stories.tsx"
            Relative = "src/ui/card.tsx"
            Expected = false
        }
        {
            Name = "trailing piece matches the end even when it also occurs earlier"
            Pattern = "*.ts"
            Relative = "src/a.ts.ts"
            Expected = true
        }
        {
            Name = "trailing piece must end the basename"
            Pattern = "*.ts"
            Relative = "src/a.ts.bak"
            Expected = false
        }
        {
            Name = "inner star matches a prefix and suffix"
            Pattern = "fake_*.ts"
            Relative = "src/api/fake_users.ts"
            Expected = true
        }
        {
            Name = "prefix and suffix may not overlap"
            Pattern = "ab*ba"
            Relative = "src/aba"
            Expected = false
        }
        {
            Name = "middle pieces must appear in order"
            Pattern = "a*c*e"
            Relative = "src/aecxe"
            Expected = true
        }
        {
            Name = "middle pieces in the wrong order do not match"
            Pattern = "a*c*d*e"
            Relative = "src/adce"
            Expected = false
        }
        {
            Name = "a bare star matches every basename"
            Pattern = "*"
            Relative = "src/api/users.ts"
            Expected = true
        }
        {
            Name = "middle piece must fit before the suffix"
            Pattern = "a*cd*d"
            Relative = "src/acd"
            Expected = false
        }
        {
            Name = "single segment literal matches any directory of that name"
            Pattern = "__fixtures__"
            Relative = "src/api/__fixtures__/user.ts"
            Expected = true
        }
        {
            Name = "slash literal matches only from the root"
            Pattern = "src/generated"
            Relative = "lib/src/generated/a.ts"
            Expected = false
        }
    ]

/// Run every pattern case, plus the empty-pattern shortcut.
let tests =
    testList (
        "Unit: esaignore patterns",
        (cases
         |> List.map (fun case ->
             test (case.Name, fun _ -> assertThat (ignored [ case.Pattern ] case.Relative) (isEqualTo case.Expected))))
        @ [
            test (
                "no patterns ignore nothing",
                fun _ -> assertThat (ignored [] "src/card.stories.tsx") (isEqualTo false)
            )
            test (
                "ignore text drops comments, blank lines, and trailing slashes",
                fun _ ->
                    assertThat
                        (parseIgnorePatterns "# comment\n\n  src/test/fixtures/  \r\ngenerated\n*.generated.ts\n")
                        (isEqualTo (Ok [ "src/test/fixtures"; "generated"; "*.generated.ts" ]))
            )
            test (
                "every line that can never exclude a file is an error with its number",
                fun _ ->
                    assertThat
                        (parseIgnorePatterns
                            "generated\n!keep.py\n/gen\n./secret.py\n\nsub/*.generated.py\nsrc\\gen\ndocs  # the manual\n")
                        (isEqualTo (
                            Error
                                [
                                    "line 2: a pattern cannot be negated with !: !keep.py"
                                    "line 3: a pattern is a path from this file's directory and starts with neither / nor ./: /gen"
                                    "line 4: a pattern is a path from this file's directory and starts with neither / nor ./: ./secret.py"
                                    "line 6: a pattern with * names one file or directory and holds no /: sub/*.generated.py"
                                    "line 7: a pattern separates directories with /: src\\gen"
                                    "line 8: a comment has a line of its own: docs  # the manual"
                                ]
                        ))
            )
        ]
    )
