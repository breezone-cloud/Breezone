package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.ChargeRuleSummary
import com.breezone.app.data.DayColor
import com.breezone.app.resources.*
import com.breezone.app.ui.nowSeconds
import com.breezone.app.ui.theme.Fz
import kotlinx.datetime.LocalDate
import kotlinx.datetime.isoDayNumber
import org.jetbrains.compose.resources.stringArrayResource
import org.jetbrains.compose.resources.stringResource

/** The friezes of what the automations plan: the same for the charger and for the climate. */
internal data class PlanPart(val start: Long, val end: Long, val color: Color, val text: String, val quiet: Boolean)

/** An automation in one sentence, from its summary. */
@Composable
internal fun ruleSentence(summary: ChargeRuleSummary): String {
    val s = summary.copy(`when` = summary.`when`.replace(Regex("^(quand|when|cuando)\\s+", RegexOption.IGNORE_CASE), ""))
    val then = s.actions.joinToString(", ")
    val head = if (s.conditions.isEmpty()) stringResource(Res.string.charge_rule_when, s.`when`, then)
    else stringResource(Res.string.charge_rule_when_if, s.`when`, s.conditions.joinToString(" ${s.joined} "), then)
    val parts = listOfNotNull(
        head,
        s.otherwise.takeIf { it.isNotEmpty() }?.let { stringResource(Res.string.charge_rule_else, it.joinToString(", ")) },
        s.over.takeIf { it.isNotEmpty() }?.let { stringResource(Res.string.charge_rule_over, it.joinToString(", ")) },
    )
    return parts.joinToString(" ; ") + "."
}

@Composable
private fun tempoTone(color: DayColor): Color = when (color) {
    DayColor.Blue -> Fz.colors.cool
    DayColor.White -> MaterialTheme.colorScheme.onSurface
    DayColor.Red -> MaterialTheme.colorScheme.error
}

@Composable
internal fun HourAxis(modifier: Modifier = Modifier) {
    Row(modifier) {
        listOf("0 h", "6 h", "12 h", "18 h", "24 h").forEachIndexed { i, h ->
            if (i > 0) Spacer(Modifier.weight(1f))
            Text(h, fontSize = 10.sp, color = Fz.colors.muted)
        }
    }
}

/** A usual day, in minutes from midnight. */
@Composable
internal fun UsualDayBar(parts: List<PlanPart>) {
    Row(
        Modifier.fillMaxWidth().height(28.dp).clip(RoundedCornerShape(8.dp))
            .background(MaterialTheme.colorScheme.background)
            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(8.dp)),
    ) {
        parts.forEach { p ->
            Box(
                Modifier.weight((p.end - p.start).coerceAtLeast(1).toFloat()).fillMaxHeight().background(p.color).padding(horizontal = 6.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                if (p.end - p.start >= 180) {
                    Text(
                        p.text,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        color = if (p.quiet) Fz.colors.muted else MaterialTheme.colorScheme.onPrimary,
                    )
                }
            }
        }
    }
}

/** One local day, from midnight to midnight, with where it is now. */
@Composable
private fun DayStrip(label: String, dayColor: DayColor?, parts: List<PlanPart>) {
    val first = parts.firstOrNull()?.start ?: 0L
    val last = parts.lastOrNull()?.end ?: (first + 86_400)
    val span = (last - first).coerceAtLeast(1).toFloat()
    val now = nowSeconds()
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.width(84.dp), verticalAlignment = Alignment.CenterVertically) {
            Caption(label, maxLines = 1)
            dayColor?.let {
                Spacer(Modifier.width(4.dp))
                Box(Modifier.size(8.dp).background(tempoTone(it), CircleShape))
            }
        }
        Box(Modifier.weight(1f).height(20.dp).clip(RoundedCornerShape(6.dp)).background(MaterialTheme.colorScheme.background)) {
            Row(Modifier.fillMaxWidth().fillMaxHeight()) {
                parts.forEach { p ->
                    Box(
                        Modifier.weight(((p.end - p.start) / span).coerceAtLeast(0.001f)).fillMaxHeight().background(p.color),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (!p.quiet && p.end - p.start >= 4 * 3600) {
                            Text(p.text, fontSize = 10.sp, color = MaterialTheme.colorScheme.onPrimary, maxLines = 1, overflow = TextOverflow.Clip)
                        }
                    }
                }
            }
            if (now in (first + 1) until last) {
                Row(Modifier.fillMaxWidth().fillMaxHeight()) {
                    Spacer(Modifier.weight(((now - first) / span).coerceAtLeast(0.001f)))
                    Box(Modifier.width(2.dp).fillMaxHeight().background(MaterialTheme.colorScheme.onSurface))
                    Spacer(Modifier.weight(((last - now) / span).coerceAtLeast(0.001f)))
                }
            }
        }
    }
}

internal class PlanDay(val day: String, val color: DayColor?, val parts: List<PlanPart>)

/** Today, tomorrow, then the days by their name. */
@Composable
internal fun PlanDays(days: List<PlanDay>) {
    val names = stringArrayResource(Res.array.days_names)
    days.forEachIndexed { i, d ->
        val label = when (i) {
            0 -> stringResource(Res.string.tempo_today)
            1 -> stringResource(Res.string.tempo_tomorrow)
            else -> names[LocalDate.parse(d.day).dayOfWeek.isoDayNumber - 1]
        }
        DayStrip(label, d.color, d.parts)
    }
    HourAxis(Modifier.padding(start = 84.dp))
}

@Composable
internal fun PlanLegend(items: List<Pair<String, Color>>) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        items.forEach { (text, color) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(10.dp).clip(RoundedCornerShape(3.dp)).background(color))
                Spacer(Modifier.width(5.dp))
                Caption(text)
            }
        }
    }
}

/** A line of an application that decides in place of the automations. */
@Composable
internal fun PlanNote(title: String, text: String) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(MaterialTheme.colorScheme.surfaceVariant).padding(12.dp)) {
        Text(title, fontWeight = FontWeight.Medium)
        Caption(text)
    }
}
