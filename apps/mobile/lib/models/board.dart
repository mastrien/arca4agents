import 'agents.dart';
import 'dates.dart';
import 'decisions.dart';
import 'json.dart';
import 'projects.dart';
import 'tasks.dart';

class Board {
  final String today; // AAAA-MM-DD
  final List<TaskView> shelf, cart, done;
  final List<SessionView> sessions;
  final List<SuggestionView> suggestions;
  final List<DecisionSummaryView> pendingDecisions;
  final List<ProjectView> projects;
  final List<UpcomingItemView> upcomingSoon;
  final int windowMinutes;
  final bool privateDefault;
  /// Ordem da estante e do carrinho neste aparelho: oldest, newest ou due.
  final String taskSort;
  /// Tarefas do usuário no carrinho inteiro, sem diárias nem periódicas; não segue o filtro.
  final int cartCount;
  final int? cartLimit;
  /// Dias que uma tarefa pode ficar no carrinho.
  final int? cartLifetime;
  final bool cartAutoReturn;
  /// Tarefas do aviso de revisão da estante; zero esconde o aviso.
  final int reviewCount;
  final int reviewWeeks;

  Board.fromJson(Map<String, dynamic> j)
      : today = j['today'],
        shelf = parseList(j['shelf'], TaskView.fromJson),
        cart = parseList(j['cart'], TaskView.fromJson),
        done = parseList(j['done'], TaskView.fromJson),
        sessions = parseList(j['sessions'], SessionView.fromJson),
        suggestions = parseList(j['suggestions'], SuggestionView.fromJson),
        pendingDecisions = j['pending_decisions'] == null
            ? const []
            : parseList(j['pending_decisions'], DecisionSummaryView.fromJson),
        projects = parseList(j['projects'], ProjectView.fromJson),
        upcomingSoon = j['upcoming_soon'] == null ? const [] : parseList(j['upcoming_soon'], UpcomingItemView.fromJson),
        windowMinutes = j['window_minutes'] ?? 10,
        privateDefault = j['private_default'] ?? false,
        taskSort = j['task_sort'] ?? 'oldest',
        cartCount = j['cart_count'] ?? 0,
        cartLimit = j['cart_limit'],
        cartLifetime = j['cart_lifetime'],
        cartAutoReturn = j['cart_auto_return'] ?? false,
        reviewCount = j['review_count'] ?? 0,
        reviewWeeks = j['review_weeks'] ?? 4;

  bool get cartOverLimit => cartLimit != null && cartCount > cartLimit!;

  List<TaskView> tasks(String status) => switch (status) { 'SHELF' => shelf, 'CART' => cart, _ => done };
}

/// Tamanho da estante e do carrinho no fim de um dia; um dia ausente repete o anterior.
class StatusSnapshot {
  final String date;
  final int shelf, cart;

  StatusSnapshot.fromJson(Map<String, dynamic> j)
      : date = j['date'],
        shelf = j['shelf'],
        cart = j['cart'];
}
