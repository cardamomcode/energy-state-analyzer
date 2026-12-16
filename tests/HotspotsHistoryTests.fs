// # HotspotsHistoryTests
//
// This suite covers what the hotspots view makes of `git`: which one it runs, where a folder is in its
// repository, and how a failure reads. No command is run.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.HotspotsHistoryTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Hotspots.History

/// Run the named scenarios below.
let tests =
    testList (
        "Extension hotspots history",
        [
            test (
                "a bare git is never run on Windows",
                fun _ ->
                    let resolved = gitCommand true (Some "C:/git.exe") = Ok "C:/git.exe"
                    let bare = gitCommand false None = Ok "git"

                    assertThat resolved isTrue
                    assertThat (gitCommand true None) Result.isError
                    assertThat bare isTrue
            )
            test (
                "git output past the limit says to shorten the window",
                fun _ ->
                    let tooLarge =
                        gitFailure
                            {
                                Code = "ERR_CHILD_PROCESS_STDIO_MAXBUFFER"
                                Said = ""
                            }

                    assertThat (tooLarge.Contains "shorter window") isTrue

                    assertThat (gitFailure { Code = "128"; Said = "fatal: bad" }) (isEqualTo "git failed: fatal: bad")

                    assertThat (gitFailure { Code = "ENOENT"; Said = "" }) (isEqualTo "git could not be run here.")
            )
            test (
                "git says a folder is in a repository: where, and under what path",
                fun _ ->
                    assertThat
                        (checkoutOf "true\nfalse\nsub/dir/\n/home/me/repo\n")
                        (isEqualTo (
                            Ok
                                {
                                    Prefix = "sub/dir/"
                                    Root = "/home/me/repo"
                                }
                        ))

                    assertThat
                        (checkoutOf "true\nfalse\n\n/home/me/repo\n")
                        (isEqualTo (Ok { Prefix = ""; Root = "/home/me/repo" }))
            )
            test (
                "a shallow clone and a folder outside a repository are refused with a reason",
                fun _ ->
                    match
                        checkoutOf "true\ntrue\n\n/home/me/repo\n", checkoutOf "false\nfalse\n\n\n", checkoutOf ""
                    with
                    | Error shallow, Error outside, Error nothing ->
                        assertThat (shallow.Contains "shallow clone") (isEqualTo true)
                        assertThat (outside.Contains "not in a git repository") (isEqualTo true)
                        assertThat nothing (isEqualTo outside)
                    | _ -> failwith "expected three refusals"
            )
        ]
    )
