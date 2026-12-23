package com.reredemption.launcher.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Drawn with lines, in a square of 24. */
object Icons {
    val Back = lines("M14.5 5 L7.5 12 L14.5 19")
    val Forward = lines("M9.5 5 L16.5 12 L9.5 19")
    val Folder = lines("M3 6.5 L5 5 L9.5 5 L11.5 7.5 L21 7.5 L21 17.5 L19 19.5 L3 19.5 Z")
    val Card = lines("M6 3.5 L14.5 3.5 L18.5 7.5 L18.5 20.5 L6 20.5 Z M9.5 7 L9.5 10 M12.5 7 L12.5 10")
    val Settings = lines(
        "M4 7 L13 7 M19 7 L20 7 M16 4.5 L18.5 7 L16 9.5 L13.5 7 Z " +
            "M4 16.5 L5 16.5 M11 16.5 L20 16.5 M8 14 L10.5 16.5 L8 19 L5.5 16.5 Z",
    )
    val Fangs = lines("M4 5 C8 7.5 16 7.5 20 5 M7 6.3 L8.6 15 L10.6 7 M13.4 7 L15.4 15 L17 6.3")

    private fun lines(path: String): ImageVector =
        ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f)
            .addPath(
                addPathNodes(path),
                stroke = SolidColor(Color.White),
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
            .build()
}
