class SwitchFallback
{
    string Spaced(string command)
    {
        switch (command)
        {
            case "go":
                return "going";
            default :
                return "unknown";
        }
    }

    string Without(string command)
    {
        switch (command)
        {
            case "go":
                return "going";
            case "stop":
                return "stopped";
        }
        return "unknown";
    }
}
