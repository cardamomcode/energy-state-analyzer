// A comment is not a statement: commenting a `try` body does not make it a broad protected scope.
class RecoveryComments
{
    // Negative: two protected statements of nine; the twelve comment lines are not counted.
    void CommentedBoundary()
    {
        Load(); Parse(); Check(); Plan(); Apply(); Report();
        try
        {
            // step 1: why this call is protected
            // step 2: why this call is protected
            // step 3: why this call is protected
            // step 4: why this call is protected
            // step 5: why this call is protected
            // step 6: why this call is protected
            // step 7: why this call is protected
            // step 8: why this call is protected
            // step 9: why this call is protected
            // step 10: why this call is protected
            // step 11: why this call is protected
            // step 12: why this call is protected
            Send();
            Confirm();
        }
        catch (System.Exception)
        {
            Recover();
        }
    }

    // Positive: eight protected statements of ten, counted without the comments.
    void BroadBoundary()
    {
        Load();
        try
        {
            // The whole pipeline sits inside the boundary.
            Parse(); Check(); Plan(); Apply();
            /* A block comment is not a statement either. */
            Report(); Send(); Confirm(); Archive();
        }
        catch (System.Exception)
        {
            Recover();
        }
    }
}
