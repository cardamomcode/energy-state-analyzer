// A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.
class OversizedBlock
{
    // flagged — low: the second section has 11 steps
    Receipt FlaggedSection(Kind kind, Order order)
    {
        switch (kind)
        {
            case Kind.Simple:
                return Ship(order);
            case Kind.Custom:
                Prepare(order, Step.S1);
                Prepare(order, Step.S2);
                Prepare(order, Step.S3);
                Prepare(order, Step.S4);
                Prepare(order, Step.S5);
                Prepare(order, Step.S6);
                Prepare(order, Step.S7);
                Prepare(order, Step.S8);
                Prepare(order, Step.S9);
                Prepare(order, Step.S10);
                return Ship(order);
            default:
                return null;
        }
    }

    // clean — the second section has exactly 10 steps
    Receipt CleanSectionAtTheLimit(Kind kind, Order order)
    {
        switch (kind)
        {
            case Kind.Simple:
                return Ship(order);
            case Kind.Custom:
                Prepare(order, Step.S1);
                Prepare(order, Step.S2);
                Prepare(order, Step.S3);
                Prepare(order, Step.S4);
                Prepare(order, Step.S5);
                Prepare(order, Step.S6);
                Prepare(order, Step.S7);
                Prepare(order, Step.S8);
                Prepare(order, Step.S9);
                return Ship(order);
            default:
                return null;
        }
    }

    // flagged — medium: the else branch has 16 steps
    Receipt FlaggedElseBranch(Order order)
    {
        if (order.Ready)
        {
            return Ship(order);
        }
        else
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
            Prepare(order, Step.S11);
            Prepare(order, Step.S12);
            Prepare(order, Step.S13);
            Prepare(order, Step.S14);
            Prepare(order, Step.S15);
            return Ship(order);
        }
    }

    // clean — the inversion rule reports a condition around most of a function, and the block is left to it
    Receipt CleanOneSided(Order order)
    {
        if (order.Ready)
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
            Prepare(order, Step.S11);
            Prepare(order, Step.S12);
        }
        return Ship(order);
    }

    // flagged — low: the lambda has 11 steps
    void FlaggedLambda(List<Order> orders)
    {
        orders.ForEach(order =>
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
            Prepare(order, Step.S11);
        });
    }

    // flagged — low: the body of the loop has 11 steps
    void FlaggedLoop(List<Order> orders)
    {
        foreach (var order in orders)
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
            Prepare(order, Step.S11);
        }
    }

    // clean — the body of the loop has exactly 10 steps
    void CleanLoopAtTheLimit(List<Order> orders)
    {
        foreach (var order in orders)
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
        }
    }

    // flagged — low: the protected block has 11 steps
    void FlaggedProtectedBlock(Order order)
    {
        try
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
            Prepare(order, Step.S11);
        }
        catch (Failure)
        {
            Hold(order);
        }
    }

    // flagged — medium: the handler has 16 steps
    void FlaggedHandler(Order order)
    {
        try
        {
            Ship(order);
        }
        catch (Failure)
        {
            Recover(order, Step.S1);
            Recover(order, Step.S2);
            Recover(order, Step.S3);
            Recover(order, Step.S4);
            Recover(order, Step.S5);
            Recover(order, Step.S6);
            Recover(order, Step.S7);
            Recover(order, Step.S8);
            Recover(order, Step.S9);
            Recover(order, Step.S10);
            Recover(order, Step.S11);
            Recover(order, Step.S12);
            Recover(order, Step.S13);
            Recover(order, Step.S14);
            Recover(order, Step.S15);
            Recover(order, Step.S16);
        }
    }

    // flagged — low: the cleanup block has 11 steps
    void FlaggedCleanup(Order order)
    {
        try
        {
            Ship(order);
        }
        finally
        {
            Release(order, Step.S1);
            Release(order, Step.S2);
            Release(order, Step.S3);
            Release(order, Step.S4);
            Release(order, Step.S5);
            Release(order, Step.S6);
            Release(order, Step.S7);
            Release(order, Step.S8);
            Release(order, Step.S9);
            Release(order, Step.S10);
            Release(order, Step.S11);
        }
    }

    // clean — every block of the boundary is short
    void CleanBoundary(Order order)
    {
        try
        {
            Prepare(order, Step.S1);
            Ship(order);
        }
        catch (Failure)
        {
            Hold(order);
        }
        finally
        {
            Release(order, Step.S1);
        }
    }

    // flagged — low: the body of the condition has 11 steps, and the function does more around it
    Receipt FlaggedCondition(Order order)
    {
        Register(order);
        if (order.Ready)
        {
            Prepare(order, Step.S1);
            Prepare(order, Step.S2);
            Prepare(order, Step.S3);
            Prepare(order, Step.S4);
            Prepare(order, Step.S5);
            Prepare(order, Step.S6);
            Prepare(order, Step.S7);
            Prepare(order, Step.S8);
            Prepare(order, Step.S9);
            Prepare(order, Step.S10);
            Prepare(order, Step.S11);
        }
        Archive(order);
        return Ship(order);
    }
}
