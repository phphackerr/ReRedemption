package com.reredemption.launcher.ui

import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

val Night = Color(0xFF070505)
val Coal = Color(0xE6130E0D)
val Edge = Color(0xFF3A2C28)
val Bone = Color(0xFFEFE6DA)
val Dust = Color(0xFFA0938A)
val Blood = Color(0xFFB3121D)
val FreshBlood = Color(0xFFE5404A)
val OldBlood = Color(0xFF5C0A10)
val Moss = Color(0xFF8FBF83)

/** Everything here has its corners cut. */
val Cut = CutCornerShape(12.dp)
val SmallCut = CutCornerShape(7.dp)

val Carved = TextStyle(
    fontFamily = FontFamily.Serif,
    fontWeight = FontWeight.Medium,
    fontSize = 21.sp,
    letterSpacing = 5.sp,
    color = Bone,
)
val Heading = TextStyle(fontFamily = FontFamily.Serif, fontSize = 19.sp, letterSpacing = .5.sp, color = Bone)
val Plain = TextStyle(fontSize = 15.sp, lineHeight = 21.sp, color = Bone)
val Quiet = TextStyle(fontSize = 13.sp, lineHeight = 18.sp, color = Dust)
