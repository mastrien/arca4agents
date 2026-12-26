
class ProjectView {
  final int id;
  final String name;
  final String policy; // NONE, OWN, ALL
  final int shelf, cart, done;
  /// Silenciado: fora dos seletores e filtros, mas segue no histórico e nas estatísticas.
  final bool muted;
  /// Privado: completamente invisível e inacessível via MCP.
  final bool private;

  ProjectView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        name = j['name'],
        policy = j['policy'],
        shelf = j['shelf'],
        cart = j['cart'],
        done = j['done'],
        muted = j['muted'] ?? false,
        private = j['private'] ?? false;
}

/// Projetos que aparecem para escolher: os não silenciados, mais `keep` (o já escolhido).
List<ProjectView> selectableProjects(List<ProjectView> projects, [String? keep]) =>
    projects.where((p) => !p.muted || (keep != null && keep.isNotEmpty && p.name == keep)).toList();
