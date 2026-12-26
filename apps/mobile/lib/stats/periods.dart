import '../ui/dates.dart';

enum Granularity { day, week, month }

const _months = ['jan', 'fev', 'mar', 'abr', 'mai', 'jun', 'jul', 'ago', 'set', 'out', 'nov', 'dez'];
const weekdayLabels = ['seg', 'ter', 'qua', 'qui', 'sex', 'sáb', 'dom'];

DateTime parseDay(String s) {
  final p = s.substring(0, 10).split('-').map(int.parse).toList();
  return DateTime(p[0], p[1], p[2]);
}

DateTime addDays(DateTime d, int n) => DateTime(d.year, d.month, d.day + n);

DateTime startOfWeek(DateTime d) => addDays(d, 1 - d.weekday); // segunda (weekday 1) a domingo (7)

String _weekdayOf(DateTime d) => weekdayLabels[d.weekday - 1];

class ChartPeriod {
  final String label, tip, key;
  final DateTime end; // último dia do período
  const ChartPeriod(this.label, this.tip, this.key, this.end);
}

String periodKey(DateTime d, Granularity g) => switch (g) {
      Granularity.day => isoDay(d),
      Granularity.week => isoDay(startOfWeek(d)),
      Granularity.month => '${d.year}-${d.month}',
    };

/// 30 dias, 12 semanas ou 12 meses, terminando no período de hoje (os dois gráficos ao longo do
/// tempo usam os mesmos).
List<ChartPeriod> chartPeriods(DateTime today, Granularity g) {
  final out = <ChartPeriod>[];
  switch (g) {
    case Granularity.day:
      for (var i = 29; i >= 0; i--) {
        final d = addDays(today, -i);
        out.add(ChartPeriod(ddmm(d), '${_weekdayOf(d)}, ${ddmm(d)}', periodKey(d, g), d));
      }
    case Granularity.week:
      final current = startOfWeek(today);
      for (var i = 11; i >= 0; i--) {
        final d = addDays(current, -7 * i);
        out.add(ChartPeriod(ddmm(d), 'semana de ${ddmm(d)} a ${ddmm(addDays(d, 6))}', periodKey(d, g), addDays(d, 6)));
      }
    case Granularity.month:
      for (var i = 11; i >= 0; i--) {
        final d = DateTime(today.year, today.month - i, 1);
        final m = _months[d.month - 1];
        final label = d.month == 1 || i == 11 ? '$m ${d.year.toString().substring(2)}' : m;
        out.add(ChartPeriod(label, '$m de ${d.year}', periodKey(d, g), DateTime(d.year, d.month + 1, 0)));
      }
  }
  return out;
}

int labelEvery(Granularity g) => switch (g) { Granularity.day => 6, Granularity.week => 3, Granularity.month => 2 };
