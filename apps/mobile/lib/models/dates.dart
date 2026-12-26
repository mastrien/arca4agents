import 'json.dart';

class UpcomingItemView {
  final int id;
  final String kind; // 'event' | 'task' | 'birthday'
  final String title;
  final String date;
  final String dateLabel;
  final int daysUntil;
  final String dueLabel;
  final String dueState; // 'overdue' | 'today' | 'upcoming'
  final String? project;
  final String? group;
  final String? note;
  final String? taskStatus;
  final int? turningAge;

  UpcomingItemView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        kind = j['kind'],
        title = j['title'],
        date = j['date'],
        dateLabel = j['date_label'],
        daysUntil = j['days_until'],
        dueLabel = j['due_label'],
        dueState = j['due_state'],
        project = j['project'],
        group = j['group'],
        note = j['note'],
        taskStatus = j['task_status'],
        turningAge = j['turning_age'];
}

class BirthdayView {
  final int id;
  final String name;
  final String group;
  final int month, day;
  final int? year;
  final String? note;
  final String dateLabel;
  final String nextDate;
  final int daysUntil;
  final String dueLabel;
  final String dueState;
  final int? turningAge;

  BirthdayView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        name = j['name'],
        group = j['group'],
        month = j['month'],
        day = j['day'],
        year = j['year'],
        note = j['note'],
        dateLabel = j['date_label'],
        nextDate = j['next_date'],
        daysUntil = j['days_until'],
        dueLabel = j['due_label'],
        dueState = j['due_state'],
        turningAge = j['turning_age'];
}

class DatesOverview {
  final String today;
  final List<UpcomingItemView> upcoming;
  final List<BirthdayView> birthdays;

  DatesOverview.fromJson(Map<String, dynamic> j)
      : today = j['today'],
        upcoming = parseList(j['upcoming'], UpcomingItemView.fromJson),
        birthdays = parseList(j['birthdays'], BirthdayView.fromJson);
}
