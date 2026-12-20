// The words the shell says itself; every page's own text comes from the project.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

namespace LiminalSetup;

internal static class Strings
{
  public static string Title(string mode, string name) => mode switch
  {
	"update" => $"{name} Update",
	"modify" => $"{name} Setup",
	"repair" => $"{name} Repair",
	"uninstall" => $"{name} Uninstall",
	_ => $"{name} Setup",
  };

  public static string Working(string mode, string name) => mode switch
  {
	"update" => $"Updating {name}",
	"modify" => $"Changing {name}",
	"repair" => $"Repairing {name}",
	"uninstall" => $"Removing {name}",
	_ => $"Installing {name}",
  };

  public static string Done(string mode, string name) => mode switch
  {
	"update" => $"{name} is up to date",
	"modify" => $"{name} was changed",
	"repair" => $"{name} was repaired",
	"uninstall" => $"{name} was removed",
	_ => $"{name} is installed",
  };

  public const string Starting = "Starting";
  public const string Progress = "Overall progress";
  public const string Cancel = "Cancel";
  public const string Close = "Close";
  public const string Browse = "Browse…";
  public const string NotDrawn = "This part of the page is not drawn by this window.";
  public const string WorkingBody = "Please wait while Setup works.";
  public const string DoneBody = "Setup has finished.";
  public const string FailedTitle = "Setup could not finish";
  public const string FailedBody = "Nothing was changed.";
  public const string ExitTitle = "Exit Setup";
  public const string ExitBody = "Setup is not complete. If you exit now, nothing will be changed.\n\nExit Setup?";
  public const string Yes = "Yes";
  public const string No = "No";
  public const string CannotStart = "Setup could not open its window.";
}
