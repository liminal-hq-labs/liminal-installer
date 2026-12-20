// `{name}` placeholders in page text, and the paths the engine uses to name a node.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Text.RegularExpressions;

namespace LiminalSetup;

internal static partial class Placeholders
{
  [GeneratedRegex(@"\{([A-Za-z0-9_.-]+)\}")]
  private static partial Regex Name();

  /// Replaces `{name}` with its value, leaving a name with no value as it is (the renderer's rule).
  public static string Fill(string text, IReadOnlyDictionary<string, string> vars) =>
	  text.Length == 0 ? text : Name().Replace(text, m => vars.TryGetValue(m.Groups[1].Value, out var v) ? v : m.Value);

  /// Every node with its path: child indexes from the root joined by `.`, the root being the empty string.
  public static Dictionary<Node, string> Paths(Node root)
  {
	var map = new Dictionary<Node, string>(ReferenceEqualityComparer.Instance);
	void Walk(Node node, string path)
	{
	  map[node] = path;
	  var children = node.Children ?? [];
	  for (var i = 0; i < children.Count; i++)
	  {
		Walk(children[i], path.Length == 0 ? i.ToString() : $"{path}.{i}");
	  }
	}
	Walk(root, "");
	return map;
  }
}
