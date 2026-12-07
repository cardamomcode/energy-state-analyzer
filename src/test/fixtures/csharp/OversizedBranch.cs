// A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.
class OversizedBranch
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

    // clean — an `if` without an alternative is left to the inversion rule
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
}
